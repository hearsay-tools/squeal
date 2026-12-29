//! What a running daemon has queued. A native daemon keeps its queue in memory and writes it to
//! the store when it stops, so while it runs only its own answer tells a queued file from one
//! nothing will run (032-575).

use std::collections::{HashMap, HashSet};

use squeal_json::{Object, Value};
use squeal_store::{Snapshot, StoreError};

use crate::model::{KeyRow, Phase, TestFileRef, Validity};
use crate::reads::query;
use crate::states::{WorktreeStates, class_of};

/// The mark of a status, line or standing that must not say its files are not queued.
pub const QUEUE_UNKNOWN: &str = "queueUnknown";

/// Where the queue of one read comes from.
#[derive(Debug, Clone, Default)]
pub enum Queue {
    /// The stored rows tell it: no daemon runs, or one that writes it there.
    #[default]
    Stored,
    /// A daemon runs and did not tell it. The rows prove no file unqueued.
    Untold,
    Told(Told),
}

/// A daemon's own answer, by key. A test file's key names the file too.
#[derive(Debug, Clone)]
pub struct Told {
    revision: i64,
    /// The store's newest run just before the daemon was asked.
    newest_run: i64,
    /// Whether every queued file is in it. If not, a file it leaves out may still be queued.
    whole: bool,
    phases: HashMap<String, Phase>,
    claims: HashMap<String, String>,
}

impl Queue {
    /// The `queue` of a daemon's plain checkpoint answer.
    pub fn of(reply: &Value) -> Self {
        Self::told(reply).map_or(Self::Untold, Self::Told)
    }

    fn told(reply: &Value) -> Option<Told> {
        let queue = reply.get("queue")?;
        let mut phases = HashMap::new();
        for (name, phase) in [("queued", Phase::Queued), ("running", Phase::Running)] {
            for key in queue[name].as_array()? {
                phases.insert(key.as_str()?.to_owned(), phase);
            }
        }
        let mut claims = HashMap::new();
        if let Some(Value::Object(hints)) = queue.get("claims") {
            let keys = queue["queued"].as_array()?;
            for (index, id) in hints.iter() {
                if let Ok(i) = index.to_string_lossy().parse::<usize>()
                    && let Some(key) = keys.get(i).and_then(Value::as_str)
                    && let Some(owner) = id.as_str()
                {
                    claims.insert(key.to_owned(), owner.to_owned());
                }
            }
        }
        Some(Told {
            revision: reply["revision"].as_i64()?,
            newest_run: reply[NEWEST_RUN].as_i64()?,
            whole: queue["whole"].as_bool()?,
            phases,
            claims,
        })
    }

    /// Only a live answer for this revision may name a native claimant.
    pub(crate) fn claimant(&self, key: &str, revision: i64) -> Option<&str> {
        match self {
            Self::Told(t) if t.revision == revision => t.claims.get(key).map(String::as_str),
            _ => None,
        }
    }

    /// Take back the mark of a slow or group line: the queue is known after all.
    pub fn told_line(line: &mut Value) {
        if let Value::Object(fields) = line {
            let mut told = Object::new();
            for (name, value) in fields.iter().filter(|(name, _)| *name != QUEUE_UNKNOWN) {
                told.insert(name.clone(), value.clone());
            }
            *fields = told;
        }
    }

    /// Whether a file with no phase here is surely not queued at `revision`.
    pub(crate) fn known(&self, revision: i64) -> bool {
        match self {
            Self::Stored => true,
            Self::Untold => false,
            Self::Told(t) => t.whole && t.revision == revision,
        }
    }

    /// Mark the rows it holds, as the store shows them after the daemon stops. A stored phase
    /// stands, and so does a result. A run may have ended since the answer without one: its files
    /// keep what the store says of them, and the queue returned here is no longer known.
    pub(crate) fn mark(
        &self,
        s: &Snapshot<'_>,
        wt: &str,
        states: &mut WorktreeStates,
        keys: &mut [KeyRow],
    ) -> Result<Self, StoreError> {
        let Self::Told(told) = self else {
            return Ok(self.clone());
        };
        let ended = ended_after(s, wt, told.newest_run)?;
        let mut whole = told.whole;
        let mut unfinished = HashMap::new();
        for row in keys.iter_mut() {
            let id = row.test_file.id();
            if row.pending.is_none() {
                let own = states.file(&id).map(|f| &f.checks);
                if class_of(Some(row), own) == Validity::Current {
                    continue;
                }
                if ended.contains(&id) {
                    whole = false;
                    continue;
                }
                let phase = row.key.as_ref().and_then(|key| told.phases.get(key));
                row.pending = phase.copied();
            }
            unfinished.extend(row.pending.map(|phase| (id, phase)));
        }
        states.queue(&unfinished);
        Ok(Self::Told(Told {
            whole,
            phases: HashMap::new(),
            claims: told.claims.clone(),
            ..*told
        }))
    }
}

/// The field of `newest_run` in a daemon's answer.
pub const NEWEST_RUN: &str = "newestRun";

/// Read this before the daemon is asked for its queue: a run stored later may have ended after
/// the answer. A native daemon stores a run when it ends.
pub fn newest_run(s: &Snapshot<'_>) -> Result<i64, StoreError> {
    let sql = "SELECT COALESCE(MAX(rowid), 0) AS newest FROM runs";
    let rows = query(s, sql, (), |c| c.int("newest"))?;
    Ok(rows.first().copied().unwrap_or(0))
}

/// The files of the runs stored after `newest`.
fn ended_after(s: &Snapshot<'_>, wt: &str, newest: i64) -> Result<HashSet<String>, StoreError> {
    let sql = "SELECT test_files FROM runs WHERE rowid > ?1 AND worktree_id = ?2";
    let runs = query(s, sql, (newest, wt), |c| c.json("test_files"))?;
    let files = runs.iter().filter_map(Value::as_array).flatten();
    Ok(files
        .filter_map(TestFileRef::from_json)
        .map(|f| f.id())
        .collect())
}

#[test]
fn only_a_whole_answer_at_this_revision_proves_a_file_unqueued() {
    use squeal_json::{array, object};
    let reply = |queue: Value| object! {"revision" => 7, "newestRun" => 3, "queue" => queue};
    let queue = |whole: bool| {
        let queue = object! {"whole" => whole, "queued" => array!["k"], "running" => array![]};
        Queue::of(&reply(queue))
    };
    let held = Queue::of(&reply(
        object! {"whole"=>true,"queued"=>array!["k","other"],"running"=>array![],"claims"=>object!{"0"=>"peer"}},
    ));
    assert_eq!(held.claimant("k", 7), Some("peer"));
    assert_eq!(held.claimant("other", 7), None);
    assert_eq!(held.claimant("k", 8), None);
    assert!(Queue::Stored.known(7));
    assert!(queue(true).known(7));
    assert!(!queue(true).known(8));
    assert!(!queue(false).known(7));
    // Too large to send, or a daemon that sent none.
    assert!(!Queue::of(&reply(Value::Null)).known(7));
    assert!(!Queue::of(&object! {"revision" => 7, "newestRun" => 3}).known(7));
}

/// The daemon named `a` and `b` as running and not `c`. Runs of `b` and `c` were stored after it
/// was asked, and none has a result.
#[test]
fn a_run_stored_after_the_answer_is_newer_than_it() {
    use squeal_json::{array, object};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let db = rusqlite::Connection::open(&path).unwrap();
    let run = |worktree: &str, file: &str| {
        let files = format!(r#"[{{"project":"p","path":"{file}"}}]"#);
        db.execute("INSERT INTO runs VALUES (?,?)", [worktree, &files])
            .unwrap();
    };
    db.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA user_version=1;
         CREATE TABLE runs (worktree_id TEXT, test_files TEXT)",
    )
    .unwrap();
    run("w", "a");
    let read = |f: &mut dyn FnMut(&Snapshot<'_>)| {
        squeal_store::read(&path, squeal_store::StoreKind::Main, |s| {
            f(s);
            Ok(())
        })
        .unwrap();
    };
    let mut newest = 0;
    read(&mut |s| newest = newest_run(s).unwrap());
    let queue = object! {"whole" => true, "queued" => array![], "running" => array!["ka", "kb"]};
    let told =
        Queue::of(&object! {"revision" => 7, NEWEST_RUN => newest, "queue" => queue.clone()});
    let marked = || {
        let row = |path: &str| KeyRow {
            test_file: TestFileRef {
                project: "p".into(),
                path: path.into(),
            },
            key: Some(format!("k{path}")),
            revision: 7,
            pending: None,
        };
        let mut keys = [row("a"), row("b"), row("c")];
        let mut known = false;
        read(&mut |s| {
            let queue = told.mark(s, "w", &mut WorktreeStates::default(), &mut keys);
            known = queue.unwrap().known(7);
        });
        (keys.map(|k| k.pending), known)
    };
    let running = Some(Phase::Running);
    // Another worktree's run says nothing here.
    run("other", "b");
    assert_eq!(marked(), ([running, running, None], true));
    run("w", "b");
    run("w", "c");
    assert_eq!(marked(), ([running, None, None], false));
}
