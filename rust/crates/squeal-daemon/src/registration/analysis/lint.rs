//! One warm provider per tool. Store calls are separate, bounded writer jobs;
//! never lend a SQL connection to a provider.
mod trigger;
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
        let batch = Arc::new(batch);
        let all = batch.clone();
        let done = self.write(move |tx| all.apply(tx));
        // What the pass proved to stand still during the call stays by its key,
        // or a tree that keeps moving lints it forever. A failure here reports
        // itself and fences the lane.
        if done.is_err() && self.stale() && batch.has_results() {
            let _ = self.keep(move |tx| batch.apply_results(tx));
        }
        done.map_err(sql)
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
pub(super) fn policy(input: &Input) -> io::Result<LintPolicy> {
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
        let mut ox = OxlintOptions::new(env.root(), node, env.vars().clone(), env.temp());
        ox.live_pid = db.pids[0].clone();
        let ox = OxlintProvider::new(ox);
        let mut es = EslintOptions::new(
            env.root(),
            node,
            env.vars().clone(),
            bundle.with_file_name("lint-worker.mjs"),
        );
        es.live_pid = db.pids[1].clone();
        let es = EslintProvider::new(es);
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
        // Before any read of the pass: what moved since then can be in no kept result.
        let now = epoch()?;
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
        let (pause_in, idle_in) = trigger::delays(db, input, now)?;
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
            pause_in,
            idle_in,
            refused: None,
        };
        let permits = db.permits.as_ref().expect("the lint lane has permits");
        let generation = db.generation();
        let admit = |part| match part {
            LintPart::Edit => permits.edit(generation),
            LintPart::Backlog => permits.backlog(generation),
        };
        let mut status = Progress::default();
        let (mut missing, mut linted) = (vec![], false);
        for tool in [LintTool::Oxlint, LintTool::Eslint] {
            if db.stale() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            if let Some(g) = policy.group_of(tool).filter(|g| g.at != LintMoment::Edit) {
                let requested = input.groups.contains(&g.name);

                let named = input.named.get(&g.name);
                if !requested && (!input.promoted.is_empty() || named.is_some()) {
                    let selected = source
                        .files
                        .iter()
                        .filter(|(p, _)| {
                            input.promoted.contains(p)
                                || named.is_some_and(|paths| paths.contains(p))
                        })
                        .cloned()
                        .collect::<Vec<_>>();
                    trigger::release(db, tool, &selected, false)?;
                }
                if requested {
                    trigger::release(db, tool, &source.files, false)?;
                }
            }
            let report = run_tool(db, input, tool, || {
                match tool {
                    LintTool::Oxlint => {
                        providers
                            .oxlint
                            .run_admitted(&source, &policy, || db.stale(), admit)
                    }
                    LintTool::Eslint => {
                        providers
                            .eslint
                            .run_admitted(&source, &policy, || db.stale(), admit)
                    }
                }
                .map_err(io::Error::other)
            })?;
            match (&report.failed, &report.off) {
                (None, Some(off)) if not_installed(off) => missing.push(tool),
                (None, None) => linted |= policy.tools.contains(&tool),
                _ => status.problem = true,
            }
            if let Some(at) = report.wake_at {
                status.wake_at = Some(status.wake_at.map_or(at, |w| w.min(at)));
            }
        }
        // Spec 017 D11: a tool that is not installed is no failure while
        // another lints, unless it left rows that would pass for current.
        let (committed, left) = db.read(|tx| {
            let left = match missing.as_slice() {
                [] => false,
                _ if !linted => true,
                tools => tools.iter().try_fold(false, |left, tool| {
                    let rows = "SELECT EXISTS(SELECT 1 FROM states s JOIN checks c
                        ON c.id=s.check_id WHERE s.worktree_id=? AND c.tool=?)";
                    Ok::<_, rusqlite::Error>(
                        left || tx.query_row(rows, (&db.id, tool.as_str()), |r| r.get(0))?,
                    )
                })?,
            };
            Ok((Progress::lint(tx, &db.id)?, left))
        })?;
        status.problem |= left;
        if !status.problem {
            self.sources.ack();
        }
        Ok(Progress {
            problem: status.problem,
            wake_at: status.wake_at,
            pending: committed.pending || status.wake_at.is_some(),
            ..committed
        })
    }
}

// The off reasons D11 hides while another tool lints (`surface/snapshot.rs`).
fn not_installed(off: &str) -> bool {
    off.starts_with("no ESLint installed in ") || off.starts_with("no oxlint installed in ")
}

// A commit may have arrived before the provider's first cursor. Establish
// availability on this lane before persisting a release. Keep intent until
// the conditional writer acknowledges it, then consume once, including
// across superseding publications, capacity retries and timer wakes.
fn run_tool(
    db: &Backend,
    input: &Input,
    tool: LintTool,
    mut run: impl FnMut() -> io::Result<LintPassReport>,
) -> io::Result<LintPassReport> {
    let paths = input.releases.lock().unwrap().paths(input, tool);
    if paths.is_empty() {
        return run();
    }
    let scope = lint_scope(&db.id, tool);
    let available = || {
        db.read(|tx| {
            let store = squeal_lint::store::LintTx::new(tx);
            Ok(store.meta(&format!("lint-cursor:{scope}"))?.is_some()
                && store.meta(&format!("lint-off:{scope}"))?.is_none())
        })
    };
    if !available()? {
        let report = run()?;
        if report.interrupted || db.stale() {
            return Ok(report);
        }
        if report.off.is_some() || report.failed.is_some() {
            let mut releases = input.releases.lock().unwrap();
            if !db.stale() {
                releases.acknowledge(tool, paths);
            }
            return Ok(report);
        }
        if !available()? {
            return Ok(report);
        }
    }
    trigger::release(db, tool, &paths, true)?;
    input.releases.lock().unwrap().acknowledge(tool, paths);
    run()
}
