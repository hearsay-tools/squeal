//! One warm provider per tool. Store calls are separate, bounded writer jobs;
//! never lend a SQL connection to a provider.
use super::*;
use squeal_engine::install::DiskInstall;
use squeal_json::Value;
use squeal_keys::packages::installed_dependencies;
use squeal_lint::{
    core::LintTool,
    pass::*,
    provider::{eslint::*, oxlint::*},
    store::{LintBackend, LintBatch, LintQuery},
};
use std::{io::Read, process::Stdio, time::Instant};

fn sql(e: io::Error) -> rusqlite::Error {
    rusqlite::Error::ToSqlConversionFailure(Box::new(e))
}
impl LintBackend for Backend {
    fn snapshot(&self, read: LintQuery<'_>) -> rusqlite::Result<()> {
        self.read(read).map_err(sql)
    }
    fn commit(&self, batch: LintBatch) -> rusqlite::Result<()> {
        self.write(move |tx| batch.apply(tx)).map_err(sql)
    }
}

fn strings(v: &Value) -> io::Result<Vec<String>> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| {
            s.as_str()
                .map(String::from)
                .ok_or_else(|| io::Error::other("non-UTF8 lint policy"))
        })
        .collect()
}
fn tools(v: &Value) -> io::Result<Vec<LintTool>> {
    strings(v)?
        .iter()
        .map(|s| LintTool::parse(s).ok_or_else(|| io::Error::other("unsupported lint tool")))
        .collect()
}
fn policy(input: &Input) -> io::Result<LintPolicy> {
    let p = &input.policy.policy;
    let lint = p.get("lint").unwrap();
    let mut policy = LintPolicy {
        enabled: lint["enabled"].as_bool() == Some(true),
        tools: tools(&lint["tools"])?,
        include: strings(&lint["include"])?,
        exclude: strings(&lint["exclude"])?,
        groups: vec![],
    };
    for group in p.get("checks").unwrap().as_array().unwrap() {
        let Some(selected) = group.get("lint") else {
            continue;
        };
        let at = match group["at"].as_str() {
            Some("edit") => LintMoment::Edit,
            Some("pause") => LintMoment::Pause,
            Some("stop") => LintMoment::Stop,
            Some("manual") => LintMoment::Manual,
            Some("commit") => LintMoment::Commit,
            _ => return Err(io::Error::other("unsupported lint trigger")),
        };
        let name = group["name"]
            .as_str()
            .ok_or_else(|| io::Error::other("non-UTF8 lint group"))?
            .to_owned();
        policy.groups.push(LintGroup {
            name,
            at,
            tools: if selected.as_bool() == Some(true) {
                policy.tools.clone()
            } else {
                tools(selected)?
            },
        });
    }
    Ok(policy)
}

fn node_major(env: &WorktreeEnv) -> io::Result<i64> {
    use rustix::fs::{OFlags, fcntl_setfl};
    let node = env
        .session_node()
        .ok_or_else(|| io::Error::other("missing provider Node"))?;
    let mut child = env
        .command(node)?
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let end = Instant::now() + Duration::from_secs(2);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) if Instant::now() < end => thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                child.wait()?;
                return Err(io::Error::other("provider Node version probe failed"));
            }
        }
    }
    let pipe = child.stdout.take().unwrap();
    fcntl_setfl(&pipe, OFlags::NONBLOCK)?;
    let mut version = String::new();
    pipe.take(128).read_to_string(&mut version)?;
    version
        .strip_prefix('v')
        .and_then(|v| v.split_once('.'))
        .and_then(|(major, _)| major.parse().ok())
        .ok_or_else(|| io::Error::other("invalid provider Node version"))
}

struct Providers {
    env: Arc<WorktreeEnv>,
    oxlint: LintPass<OxlintProvider>,
    eslint: LintPass<EslintProvider>,
}
impl Providers {
    fn new(db: &Arc<Backend>, input: &Input, bundle: &std::path::Path) -> io::Result<Self> {
        let env = &input.env;
        let major = node_major(env)?;
        let node = env.session_node().unwrap();
        let options = |tool| LintPassOptions::new(env.root(), &db.id, tool, input.format, major);
        let ox = OxlintProvider::new(OxlintOptions::new(
            env.root(),
            node,
            env.vars().clone(),
            env.temp(),
        ));
        let es = EslintProvider::new(EslintOptions::new(
            env.root(),
            node,
            env.vars().clone(),
            bundle.with_file_name("lint-worker.mjs"),
        ));
        Ok(Self {
            env: env.clone(),
            oxlint: LintPass::with_backend(options(LintTool::Oxlint), db.clone(), ox),
            eslint: LintPass::with_backend(options(LintTool::Eslint), db.clone(), es),
        })
    }
}

pub(super) struct Lint {
    bundle: PathBuf,
    providers: Option<Providers>,
    sources: sources::Sources,
}
impl Lint {
    pub fn new(bundle: PathBuf) -> Self {
        Self {
            bundle,
            providers: None,
            sources: Default::default(),
        }
    }
}
impl Consumer for Lint {
    fn run(&mut self, db: &Arc<Backend>, input: &Input) -> io::Result<Progress> {
        let policy = policy(input)?;
        if !policy.enabled {
            self.providers = None;
            self.sources = Default::default();
            return Ok(Progress::default());
        }
        self.sources.update(db, input)?;
        let disk = DiskInstall::new(input.env.root())?;
        let installed = installed_dependencies(&disk, "")?.fingerprint;
        disk.finish()?;
        if self
            .providers
            .as_ref()
            .is_none_or(|p| !Arc::ptr_eq(&p.env, &input.env))
        {
            self.providers = Some(Providers::new(db, input, &self.bundle)?);
        }
        let providers = self.providers.as_mut().unwrap();
        let now = epoch()?;
        let pause = (input.at + 3000 - now).max(0);
        let source = LintRevision {
            revision: input.revision,
            files: input
                .files
                .iter()
                .map(|(p, f)| (p.clone(), f.blob.clone()))
                .collect(),
            changes: self
                .sources
                .changes
                .iter()
                .map(|(p, r)| (*r, p.clone()))
                .collect(),
            ignored: self.sources.ignored.iter().cloned().collect(),
            installed,
            now,
            pause_in: pause,
            idle_in: pause,
            refused: None,
        };
        let mut status = Progress::default();
        for tool in [LintTool::Oxlint, LintTool::Eslint] {
            if db.stale() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            if let Some(g) = policy.group_of(tool) {
                let requested = input.groups.contains(&g.name);
                let commit = g.at == LintMoment::Commit;
                if requested || commit {
                    let paths = source
                        .files
                        .iter()
                        .filter(|(p, _)| requested || self.sources.committed.contains(p))
                        .cloned()
                        .collect::<Vec<_>>();
                    release(db, tool, &paths, commit)?;
                }
            }
            let report = match tool {
                LintTool::Oxlint => providers.oxlint.run_until(&source, &policy, || db.stale()),
                LintTool::Eslint => providers.eslint.run_until(&source, &policy, || db.stale()),
            }
            .map_err(io::Error::other)?;
            if report.failed.is_some() || report.off.is_some() {
                status.problem = true;
            }
            if let Some(at) = report.wake_at {
                status.wake_at = Some(status.wake_at.map_or(at, |w| w.min(at)));
            }
        }
        self.sources.ack();
        (status.fail,status.unknown,status.pending)=db.read(|tx|tx.query_row("SELECT count(*) FILTER(WHERE outcome='fail' AND stale=0),count(*) FILTER(WHERE outcome='unknown'),count(*) FILTER(WHERE outcome='pending' OR stale!=0)>0 FROM states WHERE worktree_id=?",[&db.id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))))?;
        status.pending |= status.wake_at.is_some();
        Ok(status)
    }
}

// Release exactly these observed blobs. Decode and encode outside the writer;
// a racing release is not permission to overwrite another mapping.
fn release(
    db: &Backend,
    tool: LintTool,
    paths: &[(String, String)],
    commit: bool,
) -> io::Result<()> {
    use squeal_lint::store::LintTx;
    if paths.is_empty() {
        return Ok(());
    }
    let mut updates = vec![];
    for name in ["release", "committed"] {
        if !commit && name == "committed" {
            continue;
        }
        let key = format!("lint-{name}:{}", lint_scope(&db.id, tool));
        let old = db.read(|tx| LintTx::new(tx).meta(&key))?;
        let mut map = old
            .as_deref()
            .and_then(|s| squeal_json::parse(s).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        for (path, blob) in paths {
            map.insert(
                path,
                if name == "release" {
                    Value::from(blob)
                } else {
                    Value::from((blob, 0_i64))
                },
            );
        }
        updates.push((key, old, squeal_json::to_string(&map.into())));
    }
    db.write(move |tx| {
        let store = LintTx::new(tx);
        for (key, old, next) in &updates {
            if store.meta(key)? != *old {
                return Err(rusqlite::Error::InvalidQuery);
            }
            store.set_meta(key, next)?;
        }
        Ok(())
    })
}
