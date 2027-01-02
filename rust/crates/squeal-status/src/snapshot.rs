//! `snapshot()` (`src/core/status/snapshot.ts` :192): the sections of the section crates spliced
//! in TypeScript's key order, inside the caller's one read transaction of the main store.

use std::{collections::HashSet, path::Path};

use squeal_code::Collation;
use squeal_json::{Object, Value};
use squeal_presence::host::{HostEnv, HostProbes, host_load};
use squeal_presence::{
    DaemonView, RevisionCommit, System, daemon_view, live_daemon_version, status_identity,
};
use squeal_sections::code::code_status;
use squeal_sections::daemon_notes::{daemon_notes, listing_failed};
use squeal_sections::imports::{imports_of, read_imports, squeal_mismatch_of};
use squeal_sections::inputs::{DaemonState, HeaderFacts};
use squeal_sections::lint::{LintInputs, lint_status_of};
use squeal_sections::notes::notes;
use squeal_sections::remote::{containers_of, remote_of};
use squeal_sections::runtime::runtime_files;
use squeal_states::model::{KeyRow, Validity};
use squeal_states::states::{WorktreeStates, class_of};
use squeal_states::{
    FingerprintRules, Inputs, QUEUE_UNKNOWN, Queue, StatesSections, states_sections,
};
use squeal_store::layout::{StorePaths, worktree_id_for};
use squeal_store::repos::{ShellSession, latest_revision, worktree};
use squeal_store::{SCHEMA_VERSION, Snapshot, StoreError};
use squeal_text::detail::checks::{UNCONFIRMED_UNTOLD, unconfirmed_text};

mod shared;
use crate::policy::Policies;
use crate::unknown::unknown_files;
use crate::{Daemon, Source, Thrown};
use shared::{Pending, Shared};

/// `PAYLOAD_SCHEMA_VERSION`.
const PAYLOAD_SCHEMA_VERSION: i64 = 1;
/// `CLOSURE_METHOD`.
const CLOSURE_METHOD: &str = "static imports plus declared inputs";

/// What a snapshot reads beside the store.
pub struct Reads<'a> {
    /// The worktree root the read was asked from (`findWorktreeRoot(cwd)`).
    pub root: &'a Path,
    /// `resolveCommonDir(root)`, which holds the store.
    pub common_dir: &'a Path,
    pub host_env: &'a HostEnv,
    pub uid: u32,
    /// The read's clock (`now()`, `SQUEAL_TEST_NOW_MS` when pinned).
    pub now: f64,
    /// The real clock, which the lint block's CPU wait reads (`Date.now()` in `readCpuWait`).
    pub wall_ms: f64,
    pub shell: &'a ShellSession,
    pub collation: &'a Collation,
    pub policies: &'a Policies,
    pub fingerprint: &'a FingerprintRules,
    /// This binary's version (`squealVersion()`), for `ignoredConfig`.
    pub version: &'a str,
    pub imports: ImportsDetail,
}

/// `ImportsDetail` (row 018-84): how much of the imports a read reads. `Newest`, the default
/// text's, gives `newestImport` (which `--json` leaves out); `All`, `--full`'s, every import
/// with a file here as `imports`; `None`, a read of named paths, no import at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportsDetail {
    None,
    Newest,
    All,
}

impl ImportsDetail {
    /// `importsDetail(full, named)`. A large store holds hundreds of imports
    /// with a row for each test file: never read them all without `--full`.
    pub fn of(full: bool, named: bool) -> Self {
        match (full, named) {
            (true, _) => Self::All,
            (_, true) => Self::None,
            _ => Self::Newest,
        }
    }
}

/// The test files whose import list the daemon has not confirmed since its start. A
/// runner that cannot list says so itself, and then nothing reads the lists.
///
/// Before its first listing that is each file with a result, but for those of
/// node:test: no runner has to say what these import, and the start has compared it
/// with the disk (032-1051).
///
/// A daemon that runs and did not say it can have any of these open. Then the second
/// value is true, and the number is how many it can be.
fn unconfirmed(
    s: &Snapshot<'_>,
    source: Source<'_>,
    header: &Object,
    (wt, states, keys): (&str, &WorktreeStates, &[KeyRow]),
) -> Result<(i64, bool), StoreError> {
    let Source::Live(daemon) = source else {
        return Ok((0, false));
    };
    let fails = ["awaitingInstall", "failedRunners"];
    let untold = match daemon.unconfirmed {
        // No daemon was asked, or none runs.
        None if matches!(daemon.queue, Queue::Stored) => return Ok((0, false)),
        None => true,
        Some(n) if !daemon.unlisted || fails.iter().any(|k| header.get(k).is_some()) => {
            return Ok((n, false));
        }
        Some(_) => false,
    };
    let runners = s.meta(&format!("runners:{wt}"))?;
    let runners = runners.and_then(|r| squeal_json::parse(&r).ok());
    let all = runners.as_ref().and_then(Value::as_array);
    let compared: HashSet<_> = (all.into_iter().flatten())
        .filter(|r| r["runner"] == "node-test")
        .filter_map(|r| r["project"].as_str())
        .collect();
    let has = |row: &&KeyRow| {
        let own = states.file(&row.test_file.id()).map(|f| &f.checks);
        class_of(Some(row), own) == Validity::Current
    };
    let rows = keys.iter().filter(has);
    let open = rows.filter(|row| !compared.contains(row.test_file.project.as_str()));
    Ok((open.count() as i64, untold))
}

/// The snapshot of the worktree at `reads.root`, or what TypeScript throws while building it.
pub(super) fn snapshot(
    s: &Snapshot<'_>,
    reads: &Reads<'_>,
    source: Source<'_>,
) -> Result<Result<Pending, Thrown>, StoreError> {
    let wt = match worktree_id_for(reads.root) {
        Ok(id) => id,
        Err(error) => return Ok(Err(Thrown::Io(error))),
    };
    let root = reads.root.to_string_lossy();
    let row = worktree(s, &wt)?;
    let latest = latest_revision(s, &wt)?;
    // Presence also determines standings and listing failures. Set it before
    // assembling those sections, not by patching the rendered daemon line.
    let view = match source {
        Source::Live(&Daemon {
            heartbeat: Some(last_heartbeat_at),
            ..
        })
        | Source::Scratch(_, last_heartbeat_at) => DaemonView::Alive {
            last_heartbeat_at,
            stopping: None,
            short: None,
            late: None,
        },
        Source::Live(daemon) => {
            let common = Some(reads.common_dir);
            match daemon_view(s, &wt, reads.now, row.as_ref(), common, &System)? {
                // It answered now. Only a stop here says that it does not serve this worktree.
                DaemonView::Down(d) if daemon.busy && !d.stopped => DaemonView::Alive {
                    last_heartbeat_at: reads.now as i64,
                    stopping: None,
                    short: None,
                    late: None,
                },
                stored => stored,
            }
        }
    };
    let daemon = squeal_states::DaemonView(view.to_json());
    let at = row
        .as_ref()
        .map_or(root.as_ref(), |w| w.root.as_str())
        .to_owned();
    let probes = HostProbes::with_env(
        row.as_ref().map(|w| w.common_dir.as_str()),
        reads.host_env.clone(),
        reads.uid,
    );
    let policy_of = |r: &str| reads.policies.view(r);
    let queue = match source {
        Source::Live(daemon) => &daemon.queue,
        Source::Scratch(..) => &Queue::Stored,
    };
    #[allow(clippy::cast_possible_truncation)]
    let inputs = Inputs {
        worktree_id: &wt,
        worktree: row.as_ref(),
        latest: latest.as_ref(),
        root: &root,
        now: reads.now as i64,
        daemon: &daemon,
        queue,
        load: &host_load,
        policy: &policy_of,
        probes: &probes,
        fingerprint: reads.fingerprint,
    };
    let StatesSections {
        json: states,
        states: worktree_states,
        keys,
        queue_known,
    } = states_sections(s, &inputs, reads.collation)?;
    if let Some(error) = reads.policies.failed() {
        return Ok(Err(Thrown::Policy(error)));
    }
    let empty = Object::new();
    let header = states
        .get("header")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let commit = header.get("commit").map(revision_commit);
    let identity = match status_identity(reads.root, latest.as_ref(), commit.as_ref(), &view) {
        Ok(identity) => identity,
        Err(error) => return Ok(Err(Thrown::Io(error))),
    };
    let policy = reads.policies.of(&at);
    let at_path = Path::new(&at);
    let alive = if view.is_alive() {
        DaemonState::Alive
    } else {
        DaemonState::NotAlive
    };

    let mut o = Object::new();
    o.insert("schemaVersion", PAYLOAD_SCHEMA_VERSION);
    o.insert("available", true);
    o.insert("worktreeId", wt.as_str());
    o.insert("worktreeRoot", at.as_str());
    for (key, value) in header.iter() {
        o.insert(key.clone(), value.clone());
    }
    if !queue_known {
        o.insert(QUEUE_UNKNOWN, true);
    }
    if let (n @ 1.., untold) = unconfirmed(s, source, &o, (&wt, &worktree_states, &keys))? {
        o.insert("unconfirmedImports", n);
        if untold {
            o.insert(UNCONFIRMED_UNTOLD, true);
        }
        let note = unconfirmed_text(n as f64, untold, &"squeal".into());
        o.insert("unconfirmedNote", note);
    }
    for (key, value) in identity.fields() {
        o.insert(key, value);
    }
    o.insert("daemon", view.to_json());
    copy(&states, &mut o, "holds");
    copy(&states, &mut o, "knownFailures");
    copy(&states, &mut o, "knownFailureCounts");
    copy(&states, &mut o, "inherited");
    // `importsOf(..., detail)`: `newestImport` is the default text's alone (`statusSnapshotJson`
    // leaves it out); `--full` reads every import as `imports`.
    let shared_ref = policy.shared_ref();
    let imports = match reads.imports {
        ImportsDetail::None => Vec::new(),
        ImportsDetail::Newest => {
            let of = imports_of(s, &wt, &keys, shared_ref.is_some())?;
            splice(&mut o, of.fragment);
            of.imports
        }
        ImportsDetail::All => {
            let all = read_imports(s, &wt, &keys, false)?;
            if !all.is_empty() {
                o.insert("imports", Value::Array(all.clone()));
            }
            all
        }
    };
    let shared = if let Some(reference) = shared_ref {
        // Reserve the key's place. D19 fills it after the store read (including D21) ends.
        o.insert("shared", Value::Null);
        Some(Shared::new(
            reference,
            at_path,
            &imports,
            squeal_mismatch_of(s, &wt)?,
        ))
    } else {
        None
    };
    copy(&states, &mut o, "breakdown");
    o.insert("closureMethod", CLOSURE_METHOD);
    o.insert("storeSchemaVersion", SCHEMA_VERSION);
    o.insert(
        "notes",
        Value::Array(notes(s, &wt)?.into_iter().map(Value::from).collect()),
    );
    let daemon_notes = daemon_notes(s, &wt)?;
    o.insert("daemonNotes", Value::Array(daemon_notes.clone()));
    splice(&mut o, remote_of(s, &wt)?);
    splice(&mut o, containers_of(s, &wt)?);
    let facts = HeaderFacts {
        revision: header.get("revision").and_then(number),
        test_files_listed: header.get("testFilesListed").and_then(Value::as_bool),
    };
    splice(&mut o, listing_failed(&daemon_notes, &facts, alive));
    copy(&states, &mut o, "checkpoint");
    let excluded = squeal_policy::status::vitest_excluded(at_path, &policy.loaded);
    if !excluded.projects.is_empty() {
        o.insert("vitestExcluded", strings(&excluded.projects));
    }
    if !excluded.files.is_empty() {
        o.insert("vitestExcludedFiles", strings(&excluded.files));
    }
    if let Some(problems) = squeal_policy::status::config_problems(&policy.loaded) {
        if let Some(fallback) = policy.loaded.fallback() {
            o.insert("configFallback", fallback);
        }
        o.insert("configProblems", strings(problems));
    }
    let live = live_daemon_version(row.as_ref(), &view);
    crate::open::insert_ignored(&mut o, &policy.loaded, live, reads.version);
    splice(&mut o, runtime_files(s, &wt, &keys, &policy.runtime())?);
    copy(&states, &mut o, "pendingRetries");
    splice(
        &mut o,
        unknown_files(
            s,
            &wt,
            &worktree_states,
            &keys,
            (policy.lookup_only(), queue_known),
            reads,
        )?,
    );
    copy(&states, &mut o, "runsOpen");
    copy(&states, &mut o, "outstanding");
    copy(&states, &mut o, "pendingTestFiles");
    copy(&states, &mut o, "slowSlot");
    copy(&states, &mut o, "focused");
    // `worktree?.commonDir ?? resolveCommonDir(at)`: the row's, else the one the store was found by.
    let common = row.as_ref().map_or(reads.common_dir.to_path_buf(), |w| {
        Path::new(&w.common_dir).to_path_buf()
    });
    let paths = match source {
        Source::Scratch(paths, _) => paths,
        Source::Live(_) => &StorePaths::of(&common),
    };
    let code = policy.code();
    splice(
        &mut o,
        code_status(s, &wt, Some(&paths.code), &code, reads.shell),
    );
    let lint = LintInputs {
        enabled: policy.lint_enabled(),
        store: &paths.lint,
        worktree_id: &wt,
        shell: reads.shell,
        collation: reads.collation,
        now_ms: reads.wall_ms,
    };
    splice(&mut o, lint_status_of(s, &lint)?);
    Ok(Ok(Pending { fields: o, shared }))
}

/// `header.commit` as `statusIdentity` reads it.
fn revision_commit(commit: &Value) -> RevisionCommit {
    RevisionCommit {
        head: commit
            .get("head")
            .and_then(Value::as_str)
            .map(str::to_owned),
        since_head: commit.get("sinceHead").and_then(Value::as_i64).unwrap_or(0),
        dirty: commit.get("dirty").and_then(Value::as_bool) == Some(true),
    }
}

fn number(value: &Value) -> Option<f64> {
    match value {
        #[allow(clippy::cast_precision_loss)]
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}

fn strings(list: &[squeal_json::JsString]) -> Value {
    Value::Array(list.iter().cloned().map(Value::from).collect())
}

/// `from[key]` into `to`, when `from` has it.
fn copy(from: &Object, to: &mut Object, key: &str) {
    if let Some(value) = from.get(key) {
        to.insert(key, value.clone());
    }
}

/// `{ ...to, ...fields }`.
pub fn splice(to: &mut Object, fields: Object) {
    for (key, value) in fields.iter() {
        to.insert(key.clone(), value.clone());
    }
}

#[cfg(test)]
mod queries;
