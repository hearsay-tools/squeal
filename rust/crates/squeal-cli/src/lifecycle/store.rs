//! Frozen v1 fields shared with the worktree daemons. Never hold a store
//! transaction over a socket call, subprocess, or wait for a lifetime lock.
use super::{Repo, Result, stat};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use squeal_json::Value;
use std::{
    fs::Metadata,
    io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    time::Duration,
};

/// Absent, or one plain file. 032-542: while a leaving daemon closes its
/// store, `lstat` can still find a sidecar just unlinked, with no link left.
/// Look at the name once more. What is there now needs the full check.
fn safe(path: &Path, mut seen: Option<Metadata>) -> io::Result<bool> {
    if seen.as_ref().is_some_and(|m| m.is_file() && m.nlink() == 0) {
        seen = stat(path)?;
    }
    Ok(seen.is_none_or(|m| m.is_file() && m.nlink() == 1))
}
pub(super) fn open(path: &Path, create: bool, timeout: Duration) -> Result<Connection> {
    let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    if create {
        flags |= OpenFlags::SQLITE_OPEN_CREATE;
    }
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let mut p = path.as_os_str().to_owned();
        p.push(suffix);
        if !safe(Path::new(&p), stat(Path::new(&p))?)? {
            return Err(format!("unsafe store path {}", Path::new(&p).display()).into());
        }
    }
    let db = Connection::open_with_flags(path, flags)?;
    db.busy_timeout(timeout)?;
    Ok(db)
}
pub(crate) fn lock(path: &Path, create: bool, wait: Duration) -> Result<Connection> {
    let db = open(path, create, wait)?;
    db.execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE")?;
    Ok(db)
}
pub(super) fn free(repo: &Repo) -> Result<bool> {
    if stat(&repo.lock())?.is_none() {
        return Ok(true);
    }
    match lock(&repo.lock(), false, Duration::ZERO) {
        Ok(_) => Ok(true),
        Err(e) if busy(e.as_ref()) => Ok(false),
        Err(e) => Err(e),
    }
}
impl Repo {
    pub(super) fn db(&self) -> Result<Option<Connection>> {
        let path = self.dir.join("store.sqlite");
        if stat(&path)?.is_none_or(|m| m.is_file() && m.len() == 0) {
            return Ok(None);
        }
        let db = open(&path, false, Duration::from_secs(10))?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version != 1 {
            return Err(format!("unsupported store version {version}").into());
        }
        Ok(Some(db))
    }
    pub(super) fn read(&self) -> Result<State> {
        let Some(mut db) = self.db()? else {
            return Ok(State::default());
        };
        let tx = db.transaction()?;
        self.state(&tx)
    }
    pub(super) fn state(&self, db: &Connection) -> Result<State> {
        let mut record = db
            .query_row(
                "SELECT daemon_socket, daemon_started_at, daemon_version,
                    daemon_heartbeat_at, daemon_heartbeat_interval_ms
             FROM worktrees WHERE id=? AND root=? AND daemon_socket IS NOT NULL",
                (&self.id, self.root.to_string_lossy()),
                |r| {
                    Ok(Record {
                        path: PathBuf::from(r.get::<_, String>(0)?),
                        at: r.get(1)?,
                        version: r.get(2)?,
                        beat: r.get(3)?,
                        interval: r.get(4)?,
                        token: None,
                    })
                },
            )
            .optional()?;
        if let Some(old) = &mut record {
            let token = json(db, &self.key("daemon-token"))?;
            if token["startedAt"] == old.at && token["squealVersion"].as_str() == Some(&old.version)
            {
                old.token = token["token"].as_str().map(Into::into);
            }
        }
        Ok(State {
            record,
            exit: meta(db, &self.key("daemon-exit"))?,
            claim: json(db, &self.key("daemon-handoff"))?,
            short: json(db, &self.key("daemon-handoff-short"))?,
        })
    }
    pub(super) fn change<T>(&self, apply: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let mut db = self.db()?.ok_or("missing store")?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let value = apply(&tx)?;
        tx.commit()?;
        Ok(value)
    }
}
pub(super) fn meta(db: &Connection, key: &str) -> Result<Option<String>> {
    Ok(db
        .query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
        .optional()?)
}
pub(super) fn json(db: &Connection, key: &str) -> Result<Value> {
    Ok(meta(db, key)?
        .and_then(|s| squeal_json::parse(&s).ok())
        .unwrap_or(Value::Null))
}
pub(super) fn set(db: &Connection, key: &str, value: &Value) -> Result<()> {
    if value.is_null() {
        db.execute("DELETE FROM meta WHERE key=?", [key])?;
    } else {
        db.execute(
            "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
            (key, squeal_json::to_string(value)),
        )?;
    }
    Ok(())
}
#[derive(Clone)]
pub(super) struct Record {
    pub path: PathBuf,
    pub at: i64,
    pub version: String,
    pub token: Option<String>,
    pub beat: i64,
    pub interval: i64,
}
impl Record {
    pub fn from(&self) -> String {
        let mut s = format!("{}@{}", self.version, self.at);
        if let Some(token) = &self.token {
            s.push('#');
            s.push_str(token);
        }
        s
    }
    pub fn fresh(&self, at: i64) -> bool {
        at.saturating_sub(self.beat)
            <= self
                .interval
                .saturating_mul(squeal_presence::HEARTBEAT_GRACE_INTERVALS)
    }
}
pub(super) struct State {
    pub record: Option<Record>,
    pub claim: Value,
    pub exit: Option<String>,
    pub short: Value,
}
impl Default for State {
    fn default() -> Self {
        Self {
            record: None,
            claim: Value::Null,
            exit: None,
            short: Value::Null,
        }
    }
}
impl State {
    pub fn live_claim(&self, now: i64) -> Option<&str> {
        self.claim["to"].as_str()?;
        self.claim["at"].as_i64()?;
        if self.claim["boundAt"].as_i64()? <= now {
            return None;
        }
        self.claim["from"].as_str()
    }
}

pub(super) fn busy(error: &(dyn std::error::Error + 'static)) -> bool {
    error
        .downcast_ref::<rusqlite::Error>()
        .and_then(|e| e.sqlite_error_code())
        == Some(rusqlite::ErrorCode::DatabaseBusy)
}

#[cfg(test)]
#[test]
fn a_removed_sidecar_is_absent_but_what_replaced_it_must_be_safe() {
    use std::fs;
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("store.sqlite-wal");
    // The open file pins the inode: no timing decides its zero links.
    let file = fs::File::create(&path).unwrap();
    fs::remove_file(&path).unwrap();
    let removed = || Some(file.metadata().unwrap());
    assert_eq!(removed().unwrap().nlink(), 0);
    assert!(safe(&path, removed()).unwrap());
    fs::write(&path, "").unwrap();
    assert!(safe(&path, removed()).unwrap());
    fs::hard_link(&path, tmp.path().join("other")).unwrap();
    assert!(!safe(&path, removed()).unwrap());
    assert!(!safe(&path, stat(&path).unwrap()).unwrap());
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(tmp.path().join("other"), &path).unwrap();
    assert!(!safe(&path, removed()).unwrap());
}
