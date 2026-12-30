//! 032-1095: the worktrees a native clone daemon serves, and the work that waits in each. The
//! daemon holds `<common>/squeal/locks/<worktree id>.sqlite` from before it opens a worktree
//! until it has closed it (`squeal-daemon`'s `root_lock.rs`), so the locks of its open files say
//! what is open now. The store cannot: a row and its `serving` time outlive the close.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::ErrorKind::{NotADirectory, NotFound};
use std::path::Path;

use rusqlite::Connection;
use squeal_json::Value;
use squeal_remote::summary::{FINDING_PREFIX, PREPARING_PREFIX, RemoteState, summary_facts};
use squeal_store::repos::TestFileRef;

use crate::PsSource;
use crate::model::discover::{FoundDaemon, lock_file_parts};
use crate::model::pids::PidMap;
use crate::model::sql::{all, get};
use crate::model::types::PsUnknown;
use crate::model::work::open_store;
use squeal_policy::{facts::PolicyFacts, load_bounded_policy};

/// One worktree a native daemon serves. Without a readable store only its id is known.
#[derive(Debug, Clone, PartialEq)]
pub struct ServedWorktree {
    pub id: String,
    pub root: Option<String>,
    /// Test files that wait, and that run.
    pub pending: Option<f64>,
    pub running: Option<f64>,
    /// Manual test files apart from pending, with their configured names.
    pub on_request: Option<f64>,
    pub request_groups: BTreeSet<String>,
    /// Only a published wait. Not inferred from the number of runners.
    pub wait: Option<&'static str>,
}

/// By daemon pid; a daemon whose open files cannot be read has no entry.
#[derive(Debug, Default)]
pub struct ServedReading {
    pub served: PidMap<Vec<ServedWorktree>>,
    pub unknown: Vec<PsUnknown>,
}

pub fn read_served(source: &dyn PsSource, daemons: &[FoundDaemon]) -> ServedReading {
    let mut out = ServedReading::default();
    for d in daemons.iter().filter(|d| d.is_native()) {
        let pid = squeal_json::number(d.row.pid);
        let mut name = |what: &str, why: &str| {
            let what = format!("daemon {pid} {what}");
            out.unknown.push(PsUnknown::new(what, why));
        };
        let Some(ids) = open_ids(source, d) else {
            let why = "its open files cannot be read, or it ended meanwhile";
            name("worktrees", why);
            name("work", why);
            continue;
        };
        let (rows, why) = match d.store_path.as_deref() {
            Some(path) if !ids.is_empty() => match read_store(path, &ids) {
                Ok(rows) => (rows, None),
                Err(why) => (ids.iter().map(|id| bare(id)).collect(), Some(why)),
            },
            _ => (Vec::new(), None),
        };
        if let Some(why) = why {
            name("worktrees", &why);
            name("work", &why);
        } else if rows.iter().any(|w| w.root.is_none()) {
            let why = "it is opening a worktree that its store does not name yet";
            name("worktrees", why);
            name("work", why);
        }
        let mut rows: Vec<_> = rows.into_iter().filter(|w| !deleted(w)).collect();
        rows.sort_by(|a, b| (&a.root, &a.id).cmp(&(&b.root, &b.id)));
        out.served.insert(d.row.pid, rows);
    }
    out
}

/// The ids whose lock `d` holds; `None` when that cannot be told for each open lock file.
fn open_ids(source: &dyn PsSource, d: &FoundDaemon) -> Option<Vec<String>> {
    let id_of = |path: &str| {
        let (common, id) = lock_file_parts(path)?;
        (d.common_dir.as_deref() == Some(common.as_str())).then_some(id)
    };
    let mut ids = Vec::new();
    for (path, held) in source.open_locks(d.row.pid, &|p| id_of(p).is_some())? {
        if held? {
            ids.extend(id_of(&path));
        }
    }
    ids.sort();
    ids.dedup();
    Some(ids)
}

fn bare(id: &str) -> ServedWorktree {
    ServedWorktree {
        id: id.to_owned(),
        root: None,
        pending: None,
        running: None,
        on_request: None,
        request_groups: BTreeSet::new(),
        wait: None,
    }
}

fn read_store(path: &str, ids: &[String]) -> Result<Vec<ServedWorktree>, String> {
    let store = open_store(path)?;
    let db = store.connection();
    let _ = db.execute_batch("BEGIN");
    let rows: Result<Vec<_>, String> = ids.iter().map(|id| read_one(db, id)).collect();
    let retries = if rows
        .as_ref()
        .is_ok_and(|rows| rows.iter().any(|r| !r.queued.is_empty()))
    {
        get(
            db,
            "SELECT value FROM meta WHERE key='retries' AND length(value)<=8388608",
            [],
        )
        .and_then(|row| row.map(|r| r.text("value")).transpose())
    } else {
        Ok(None)
    };
    let _ = db.execute_batch("COMMIT");
    let changed = store.changed();
    store.close();
    if changed {
        return Err(format!(
            "its store {path} changed while it was read without its WAL"
        ));
    }
    let rows = rows.map_err(|e| format!("its store {path} cannot be read: {e}"))?;
    // Never hold the read transaction while opening worktree policy files.
    let retries = retry_asks(retries?.as_deref());
    Ok(rows.into_iter().map(|r| r.classify(&retries)).collect())
}

type Queued = (TestFileRef, Option<String>);
type Retries = HashMap<String, HashSet<Queued>>;

// Like registration/drive/retries.rs: a claim names the worktree that
// will run it. Before the claim the request belongs to its asking tree.
fn retry_asks(raw: Option<&str>) -> Retries {
    let mut retries = Retries::new();
    if let Some(Value::Array(rows)) = raw.and_then(|s| squeal_json::parse(s).ok()) {
        for row in rows {
            if row["end"].is_null()
                && let Some(id) = row["claim"]["worktreeId"]
                    .as_str()
                    .or_else(|| row["askedIn"].as_str())
                && let Some(file) = TestFileRef::from_json(&row["testFile"])
                && let Some(key) = row["key"].as_str().filter(|s| !s.is_empty())
            {
                retries
                    .entry(id.to_owned())
                    .or_default()
                    .insert((file, Some(key.to_owned())));
            }
        }
    }
    retries
}

struct Reading {
    work: ServedWorktree,
    queued: Vec<Queued>,
}

impl Reading {
    fn classify(self, retries: &Retries) -> ServedWorktree {
        let mut work = self.work;
        let Some(root) = work.root.as_deref().filter(|_| !self.queued.is_empty()) else {
            return work;
        };
        let root = Path::new(root);
        // If policy can't be read, keep the store's counts. A missing key or
        // a familiar file suffix does not identify a manual group.
        let Ok(policy) = load_bounded_policy(root) else {
            return work;
        };
        let Ok(facts) = PolicyFacts::of(root, &policy) else {
            return work;
        };
        if !facts.checks() {
            return work;
        }
        let mut requested = 0;
        let claims = retries.get(&work.id);
        for row in self.queued {
            if claims.is_some_and(|files| files.contains(&row)) {
                continue;
            }
            let (TestFileRef { project, path }, _) = row;
            let group = facts.group_of(&project, &path.encode_utf16().collect::<Vec<_>>());
            if group.at == "manual" {
                work.request_groups
                    .insert(group.name.to_string_lossy().into_owned());
                requested += 1;
            }
        }
        work.pending = work.pending.map(|n| n - f64::from(requested));
        work.on_request = Some(f64::from(requested));
        work
    }
}

fn read_one(db: &Connection, id: &str) -> Result<Reading, String> {
    let mut work = bare(id);
    let mut queued = vec![];
    let Some(row) = get(db, "SELECT root FROM worktrees WHERE id = ?", [id])? else {
        return Ok(Reading { work, queued });
    };
    work.root = Some(row.text("root")?);
    let mut running = 0.0;
    let sql = "SELECT project,path,key,pending FROM test_file_keys
               WHERE worktree_id=? AND pending IS NOT NULL";
    for r in all(db, sql, [id])? {
        match r.text("pending")?.as_str() {
            "queued" => queued.push((
                TestFileRef::new(r.text("project")?, r.text("path")?),
                r.text_or_null("key")?,
            )),
            "running" => running += 1.0,
            _ => {}
        }
    }
    // A native first run can wait before its first claim. The slot queue is
    // published with its reason and cleared with it. Match only a still-named
    // key and never double-count a persisted queue entry or a running claim.
    let waiting = "SELECT value FROM meta WHERE key=? AND length(value)<=8388608";
    if let Some(row) = get(db, waiting, [format!("slot-queue:{id}")])? {
        let sql = "SELECT DISTINCT k.project,k.path,k.key
            FROM json_each(CASE WHEN json_valid(?1) THEN ?1 ELSE '[]' END) AS f
            CROSS JOIN test_file_keys k ON k.worktree_id=?2
            AND k.project=json_extract(f.value,'$.project')
            AND k.path=json_extract(f.value,'$.path') AND k.key=json_extract(f.value,'$.key')
            WHERE f.type='object' AND k.pending IS NULL";
        for r in all(db, sql, [row.text("value")?.as_str(), id])? {
            queued.push((
                TestFileRef::new(r.text("project")?, r.text("path")?),
                Some(r.text("key")?),
            ));
        }
    }
    work.running = Some(running);
    work.pending = Some(queued.len() as f64);
    work.on_request = Some(0.0);
    if !queued.is_empty() {
        let meta = "SELECT value FROM meta WHERE key=?";
        if let Some(row) = get(db, meta, [format!("remote-summary:{id}")])? {
            work.wait = remote_wait(&row.text("value")?);
        }
        if work.wait.is_none() {
            let sql = "SELECT key,value FROM meta WHERE key IN (?,?) AND length(value)<=8388608";
            let keys = [format!("slow-tier:{id}"), format!("group-tier:{id}")];
            for row in all(db, sql, keys)? {
                let Ok(activity) = squeal_json::parse(&row.text("value")?) else {
                    continue;
                };
                let waiting = |v: &Value| {
                    v["kind"].as_str() == Some("waiting") && v["for"].as_str() == Some("slot")
                };
                let held = if row.text("key")?.starts_with("slow-tier:") {
                    waiting(&activity)
                } else {
                    activity
                        .as_object()
                        .is_some_and(|o| o.iter().any(|(_, v)| waiting(v)))
                };
                if held {
                    work.wait = Some("waiting for group slot");
                    break;
                }
            }
        }
        // A fast checkpoint need not ask for a manual group. Use the actual selection.
        let open = "SELECT test_files FROM checkpoints WHERE worktree_id=?
                    AND kind='run-all' AND end_state IS NULL";
        let mut asked = HashSet::new();
        for row in all(db, open, [id])? {
            let files = row.text("test_files")?;
            if let Ok(squeal_json::Value::Array(files)) = squeal_json::parse(&files) {
                asked.extend(files.iter().filter_map(TestFileRef::from_json));
            }
        }
        queued.retain(|(file, _)| !asked.contains(file));
    }
    // A native queue lives in the owner. Its count can include durable
    // queued rows. Never add the two counts or revive an ended claim.
    if let Some(row) = get(
        db,
        "SELECT value FROM meta WHERE key=?",
        [format!("claim-wait:{id}")],
    )? && let Some((count, owner)) = row.text("value")?.split_once(':')
        && let Ok(n) = count.parse::<u32>()
        && n > 0
        && owner != id
        && get(
            db,
            "SELECT 1 FROM test_file_keys WHERE worktree_id=? AND pending='running' LIMIT 1",
            [owner],
        )?
        .is_some()
    {
        work.pending = work.pending.map(|count| count.max(n.into()));
        work.wait = Some("waiting for a run in another worktree");
    }
    Ok(Reading { work, queued })
}

fn remote_wait(line: &str) -> Option<&'static str> {
    let summary = summary_facts(line);
    if summary.lease_wait.is_some() {
        Some("waiting for lease")
    } else if summary.dormant {
        Some("remote dormant")
    } else if line.starts_with(FINDING_PREFIX) {
        Some("finding pool")
    } else if line.starts_with(PREPARING_PREFIX) {
        Some("preparing pool")
    } else {
        match summary.state {
            Some(RemoteState::Connecting) => Some("remote starting"),
            Some(RemoteState::Sleeping) => Some("remote asleep"),
            _ => None,
        }
    }
}

/// The daemon holds the lock of a deleted worktree until it notices.
fn deleted(w: &ServedWorktree) -> bool {
    w.root.as_deref().is_some_and(|root| {
        fs::symlink_metadata(Path::new(root).join(".git"))
            .is_err_and(|e| matches!(e.kind(), NotFound | NotADirectory))
    })
}
