//! All host reads happen here, before the main decision transaction.
use super::*;
use crate::{consumers::ProcessId, scratch::Scratch, writer};
use squeal_hooks::Process;
use squeal_keys::{
    files::worktree_id,
    volatile::{TempRoots, VtPattern},
};
use squeal_policy::{LoadedPolicy, load_bounded_policy};
use squeal_presence::{DaemonView, Down, host};
use squeal_states::{Collation, FingerprintRules, HarnessProcess, HeldPermit, PolicyFacts, Probes};
use squeal_worktree::WorktreeEnv;
use std::{ffi::OsStr, fs, io, path::Path, time::Instant};

/// The owner's decided views for this worktree, not a ping or a claim about keys.
pub struct Presence {
    pub header: DaemonView,
    pub news: DaemonView,
    pub edit_down: Option<Down>,
    pub rest: header::Rest,
    pub started: Option<i64>,
    pub version: Option<String>,
    pub scanned: bool,
}
impl Presence {
    pub fn down(d: Down) -> Self {
        Self {
            header: DaemonView::Down(d.clone()),
            news: DaemonView::Down(d.clone()),
            edit_down: Some(d),
            rest: header::Rest::None,
            started: None,
            version: None,
            scanned: false,
        }
    }
    /// An engine that is alive and has not keyed the last edit yet, so its
    /// last publication is not of now.
    pub(crate) fn looking(&self) -> bool {
        self.started.is_some() && !self.scanned && self.header.stopping().is_none()
    }
}

pub struct External {
    pub(super) id: String,
    pub(super) root: String,
    pub(super) at: i64,
    pub(super) process: Option<ProcessId>,
    pub(super) head: Option<J>,
    pub(super) live: Presence,
    pub(super) policy: PolicyFacts,
    pub(super) loaded: LoadedPolicy,
    pub(super) order: Collation,
    pub(super) rules: std::sync::Arc<FingerprintRules>,
    pub(super) commands: Value,
    /// The engine of this worktree did not answer this hook in time.
    pub(crate) unanswered: bool,
    gone: Vec<HarnessProcess>,
}

fn process(p: &Process) -> io::Result<Option<ProcessId>> {
    let pid = match p {
        Process::Pid(pid) | Process::Identified { pid, .. } => *pid,
    };
    let Some(namespace) = host::pid_namespace() else {
        return Ok(None);
    };
    let Some(stat) = host::read_proc_stat(&pid.to_string())? else {
        return Ok(None);
    };
    if stat.state == "Z" || !(0.0..=squeal_json::MAX_SAFE_INTEGER as f64).contains(&stat.start_time)
    {
        return Ok(None);
    }
    let start_time = stat.start_time as i64;
    if let Process::Identified {
        start_time: t,
        pid_namespace: n,
        ..
    } = p
        && (*t != start_time || *n != namespace)
    {
        return Ok(None);
    }
    Ok(Some(ProcessId {
        pid,
        start_time,
        namespace,
    }))
}

pub(super) fn deadline(end: Instant) -> io::Result<()> {
    if Instant::now() >= end {
        Err(io::ErrorKind::TimedOut.into())
    } else {
        Ok(())
    }
}
fn sized(path: &Path, max: u64) -> io::Result<()> {
    match path.symlink_metadata() {
        Ok(m) if m.is_file() && m.len() <= max => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        _ => Err(io::Error::other("oversize or non-regular hook input")),
    }
}

// Validate the complete chain and packed file before the shared HEAD reader.
fn head(root: &Path) -> io::Result<Option<String>> {
    use squeal_store::layout::{git_dir_of, resolve_common_dir};
    let dir = git_dir_of(root)?.ok_or(io::ErrorKind::NotFound)?;
    let common = resolve_common_dir(root)?.ok_or(io::ErrorKind::NotFound)?;
    let mut name = String::from("HEAD");
    for _ in 0..5 {
        let local = dir.join(&name);
        let file = if local.try_exists()? {
            local
        } else {
            common.join(&name)
        };
        sized(&file, 8192)?;
        if !file.try_exists()? {
            sized(&common.join("packed-refs"), 4 << 20)?;
            break;
        }
        let value = fs::read_to_string(file)?;
        let Some(next) = value.trim().strip_prefix("ref:") else {
            break;
        };
        let next = next.trim();
        if !next.starts_with("refs/") || next.split('/').any(|p| matches!(p, "" | "." | "..")) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        name = next.to_owned();
    }
    squeal_presence::read_git_head(root)
}

impl External {
    pub fn acquire(
        scratch: &Scratch,
        env: &WorktreeEnv,
        at: i64,
        harness: Option<&Process>,
        live: Presence,
        vt: VtPattern,
        end: Instant,
    ) -> io::Result<Self> {
        deadline(end)?;
        scratch.validate_root(env.root())?;
        let root = env
            .root()
            .to_str()
            .ok_or(io::ErrorKind::InvalidData)?
            .to_owned();
        let id = worktree_id(&root);
        if !(0..=squeal_json::MAX_SAFE_INTEGER).contains(&at)
            || live.started.is_some() != live.header.is_alive()
            || live.version.is_some() != live.header.is_alive()
            || live.scanned && (live.started.is_none() || live.header.stopping().is_some())
            // Not `t > at`: the wall clock can be set back under an engine
            // (032-768).
            || live.started.is_some_and(|t| t < 0)
            || live.news.is_alive() != live.header.is_alive()
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let head = head(env.root())?.map(J::from);
        let loaded = load_bounded_policy(env.root())?;
        let policy =
            PolicyFacts::of(env.root(), &loaded).map_err(|_| io::ErrorKind::InvalidData)?;
        let order = Collation::from_env(|k| {
            env.vars()
                .get(OsStr::new(k))
                .and_then(|v| v.to_str())
                .map(str::to_owned)
        });
        let roots = TempRoots::new(&[env.temp().to_str().ok_or(io::ErrorKind::InvalidData)?]);
        let rules = std::sync::Arc::new(FingerprintRules { roots, vt });
        let process = harness.map(process).transpose()?.flatten();
        deadline(end)?;
        let commands = writer::snapshot(scratch, StoreKind::Main, |tx| command_row(tx, &id))?;
        let entries = commands["entries"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        if entries.len() > 256 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let namespace = host::pid_namespace();
        let mut gone = vec![];
        for entry in entries {
            deadline(end)?;
            for k in ["wrapper", "child"] {
                let p = &entry[k];
                if let Some(pid) = p["pid"].as_i64() {
                    let fact = HarnessProcess {
                        pid,
                        record: object! {"pid"=>pid,"startTime"=>p["startTime"].clone(),"pidNamespace"=>p["pidNamespace"].clone()},
                    };
                    if host::harness_gone(&fact, namespace.as_deref()) {
                        gone.push(fact)
                    }
                }
            }
        }
        deadline(end)?;
        Ok(Self {
            id,
            root,
            at,
            process,
            head,
            live,
            policy,
            loaded,
            order,
            rules,
            commands,
            unanswered: false,
            gone,
        })
    }
    /// A live cut supplies this worktree's established settings. Reapply the
    /// exact fallback the engine used, before reading any policy-dependent
    /// facts. The caller still compares the complete result to that cut.
    pub(crate) fn retain_previous(&mut self, last: &LoadedPolicy) -> io::Result<()> {
        if self.loaded.needs_previous() || self.loaded.held_groups().is_some() {
            self.loaded.retain_previous(last);
            self.policy = PolicyFacts::of(Path::new(&self.root), &self.loaded)
                .map_err(|_| io::ErrorKind::InvalidData)?;
        }
        Ok(())
    }
    pub fn policy(&self) -> &LoadedPolicy {
        &self.loaded
    }
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn into_policy(self) -> LoadedPolicy {
        self.loaded
    }
    pub fn worktree(&self) -> &str {
        &self.id
    }
    pub fn head(&self) -> Option<&J> {
        self.head.as_ref()
    }
}

pub(super) fn command_row(tx: &Transaction<'_>, id: &str) -> Result<Value> {
    let key = format!("command-hold:{id}");
    let row: Option<String> = tx.query_row(
        "SELECT CASE WHEN length(CAST(value AS BLOB))<=1048576 THEN value END FROM meta WHERE key=?",
        [key],
        |r| r.get(0),
    ).optional()?;
    row.map(|s| squeal_json::parse(&s).map_err(invalid))
        .unwrap_or(Ok(Value::Null))
}

// This projection only needs recorded hold identity. No external slot access in SQL:
// an unavailable permit probe keeps the published slot description, never grants one.
impl Probes for External {
    fn harness_gone(&self, p: &HarnessProcess) -> bool {
        self.gone.contains(p)
    }
    fn pid_runs(&self, _: i64) -> bool {
        unreachable!("header reads no slot holder pid")
    }
    fn held_permits(&self, _: &str, _: f64, _: &str) -> Option<Vec<HeldPermit>> {
        None
    }
    fn slow_slot_permits(&self, _: f64) -> Option<Vec<HeldPermit>> {
        None
    }
}

// Only the two durable inputs are reusable. Re-apply live phase overrides,
// policy, time, command probes and consumer-specific header facts every time.
pub(crate) type Inventory = (WorktreeStates, Vec<KeyRow>);
/// Of the results and keys of this worktree only: a commit that spares them
/// keeps this (`Effect::spares`).
pub(crate) fn facts(s: &Snapshot<'_>, id: &str) -> Result<Inventory> {
    Ok((
        states::states::read_worktree_states(s, id).map_err(store)?,
        repos::test_file_keys(s, id).map_err(store)?,
    ))
}
pub(crate) fn inventory(tx: &Transaction<'_>, s: &Snapshot<'_>, id: &str) -> Result<Inventory> {
    let Some(e) = crate::writer::epoch(tx) else {
        return match crate::test_news::cache::Registering::facts(id) {
            Some(rows) => Ok(rows),
            None => facts(s, id),
        };
    };
    let admitted = e.admitted(id);
    if let Some((root, rows)) = e.context.get().filter(|_| admitted)
        && root == id
    {
        return Ok((**rows).clone());
    }
    let rows = e.facts(s, id)?;
    if admitted {
        let _ = e
            .context
            .set((id.into(), std::sync::Arc::new(rows.clone())));
    }
    Ok(rows)
}
