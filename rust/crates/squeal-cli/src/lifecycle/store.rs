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

/// What a look at `path` really found. While another process ends its
/// transaction or closes the store, `lstat` can still find a sidecar just
/// unlinked, with no link left (032-542). The next look can find the same file
/// again, which has no name and so is absent, or the next one unlinked
/// (032-586). Bound those looks. The caller checks whatever is returned.
pub(super) fn settled(
    path: &Path,
    mut seen: Option<Metadata>,
    mut look: impl FnMut(&Path) -> io::Result<Option<Metadata>>,
) -> io::Result<Option<Metadata>> {
    let unlinked = |m: &Metadata| m.is_file() && m.nlink() == 0;
    for _ in 0..5 {
        let Some(gone) = seen.take_if(|m| unlinked(m)) else {
            break;
        };
        std::thread::sleep(Duration::from_millis(1));
        seen = look(path)?;
        let same = |m: &Metadata| (m.dev(), m.ino()) == (gone.dev(), gone.ino());
        if seen.as_ref().is_some_and(|m| unlinked(m) && same(m)) {
            return Ok(None);
        }
    }
    Ok(seen)
}
/// Absent, or one plain file.
fn safe(
    path: &Path,
    seen: Option<Metadata>,
    look: impl FnMut(&Path) -> io::Result<Option<Metadata>>,
) -> io::Result<bool> {
    let found = settled(path, seen, look)?;
    Ok(found.is_none_or(|m| m.is_file() && m.nlink() == 1))
}
pub(super) fn open(path: &Path, create: bool, timeout: Duration) -> Result<Connection> {
    let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    if create {
        flags |= OpenFlags::SQLITE_OPEN_CREATE;
    }
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let mut p = path.as_os_str().to_owned();
        p.push(suffix);
        if !safe(Path::new(&p), stat(Path::new(&p))?, stat)? {
            return Err(format!("unsafe store path {}", Path::new(&p).display()).into());
        }
    }
    let db = Connection::open_with_flags(path, flags)?;
    db.busy_timeout(timeout)?;
    Ok(db)
}
/// The exclusive mode, which keeps the lock past a commit, comes second: in that
/// mode a `BEGIN` that waits keeps its shared lock, and two of them each wait for
/// the other's until both give up (032-596).
pub(crate) fn lock(path: &Path, create: bool, wait: Duration) -> Result<Connection> {
    let db = open(path, create, wait)?;
    db.execute_batch("BEGIN EXCLUSIVE; PRAGMA locking_mode=EXCLUSIVE")?;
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

fn version(db: &Connection) -> rusqlite::Result<i64> {
    db.query_row("PRAGMA user_version", [], |r| r.get(0))
}

fn made(db: &Connection, path: &Path, mut found: i64) -> Result<bool> {
    if found == 0 {
        if squeal_store::unmade(db, path)? {
            return Ok(false);
        }
        // The daemon may have committed the tables and version together
        // since our first read. A table alone still proves no version.
        found = version(db)?;
    }
    if found != squeal_store::SCHEMA_VERSION {
        return Err(format!("unsupported store version {found}").into());
    }
    Ok(true)
}

impl Repo {
    pub(super) fn db(&self) -> Result<Option<Connection>> {
        self.db_within(Duration::from_secs(10))
    }
    pub(super) fn db_within(&self, busy: Duration) -> Result<Option<Connection>> {
        let path = self.dir.join("store.sqlite");
        if stat(&path)?.is_none_or(|m| m.is_file() && m.len() == 0) {
            return Ok(None);
        }
        let db = open(&path, false, busy)?;
        let found = version(&db)?;
        Ok(made(&db, &path, found)?.then_some(db))
    }
    /// How many files the copy of the stable release's results has looked at.
    /// `None`: there is nothing left to copy, or the store does not say.
    pub(super) fn copied(&self) -> Option<i64> {
        let db = self.db_within(Duration::from_secs(1)).ok()??;
        squeal_daemon::results::legacy_copied(&db, &self.id).ok()?
    }
    pub(super) fn read(&self) -> Result<State> {
        self.read_within(Duration::from_secs(10))
    }
    pub(super) fn read_within(&self, busy: Duration) -> Result<State> {
        let Some(mut db) = self.db_within(busy)? else {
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
}
impl Default for State {
    fn default() -> Self {
        Self {
            record: None,
            claim: Value::Null,
            exit: None,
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

pub(crate) fn busy(error: &(dyn std::error::Error + 'static)) -> bool {
    error
        .downcast_ref::<rusqlite::Error>()
        .and_then(|e| e.sqlite_error_code())
        == Some(rusqlite::ErrorCode::DatabaseBusy)
}

/// 032-596, with 032-542's use of the lock: it outlives a commit.
#[cfg(test)]
#[test]
fn everyone_who_waits_for_a_lock_gets_it_and_a_commit_keeps_it() {
    let tmp = tempfile::tempdir().unwrap();
    // As in a repository. SQLite opens no lock behind a link, as /var on macOS.
    let path = tmp.path().canonicalize().unwrap().join("mark.lock");
    let held = std::sync::Mutex::new(());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for _ in 0..25 {
                    let db = lock(&path, true, Duration::from_secs(20)).unwrap();
                    let alone = held.try_lock().expect("two holders");
                    db.execute_batch("CREATE TABLE IF NOT EXISTS t(v); COMMIT")
                        .unwrap();
                    let next = lock(&path, true, Duration::ZERO);
                    assert!(busy(next.unwrap_err().as_ref()));
                    drop(alone);
                }
            });
        }
    });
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
    assert!(safe(&path, removed(), stat).unwrap());
    fs::write(&path, "").unwrap();
    assert!(safe(&path, removed(), stat).unwrap());
    fs::hard_link(&path, tmp.path().join("other")).unwrap();
    assert!(!safe(&path, removed(), stat).unwrap());
    assert!(!safe(&path, stat(&path).unwrap(), stat).unwrap());
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(tmp.path().join("other"), &path).unwrap();
    assert!(!safe(&path, removed(), stat).unwrap());
}

/// 032-586: every call that asks for `checkouts.lock` makes and unlinks a
/// journal. The second look can meet the same unlinked file, or the next one.
#[cfg(test)]
#[test]
fn a_journal_that_vanishes_in_every_look_is_absent_but_what_replaced_it_must_be_safe() {
    use std::fs;
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("checkouts.lock-journal");
    // Open files pin the inodes: no timing decides their zero links.
    let gone: Vec<_> = (0..8)
        .map(|_| {
            let file = fs::File::create(&path).unwrap();
            fs::remove_file(&path).unwrap();
            file
        })
        .collect();
    let at = |i: usize| Some(gone[i].metadata().unwrap());
    // The answer, and the looks after the first, when the looks find `then`.
    let replay = |then: &dyn Fn(usize) -> Option<Metadata>| {
        let mut looks = 0;
        let ok = safe(&path, at(0), |_| {
            looks += 1;
            Ok(then(looks))
        });
        (ok.unwrap(), looks)
    };
    assert_eq!(
        replay(&|_| at(0)),
        (true, 1),
        "the same file, still unlinked"
    );
    assert_eq!(replay(&|n| if n < 3 { at(n) } else { None }), (true, 3));

    fs::write(&path, "").unwrap();
    let next = |n: usize| if n < 3 { at(n) } else { stat(&path).unwrap() };
    assert_eq!(replay(&next), (true, 3), "the next journal, one link");
    let other = tmp.path().join("other");
    fs::hard_link(&path, &other).unwrap();
    assert_eq!(replay(&next), (false, 3), "a second name");
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(&other, &path).unwrap();
    assert_eq!(replay(&next), (false, 3), "a symlink");
    // A name that never comes to rest is refused after a fixed number of looks.
    assert_eq!(replay(&|n| at(n)), (false, 5));
}

#[cfg(test)]
#[test]
fn creation_between_the_version_and_table_reads_is_not_a_version_zero_store() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().canonicalize()?.join("store.sqlite");
    let writer = Connection::open(&path)?;
    writer.execute_batch("PRAGMA journal_mode=WAL")?;
    let reader = open(&path, false, Duration::ZERO)?;
    let first = version(&reader)?;
    assert_eq!(first, 0);
    assert!(!made(&reader, &path, first)?);
    writer.execute_batch("BEGIN; CREATE TABLE meta(key, value); PRAGMA user_version=1; COMMIT")?;
    assert!(made(&reader, &path, first)?);
    writer.execute_batch("PRAGMA user_version=0")?;
    let err = made(&reader, &path, version(&reader)?).unwrap_err();
    assert_eq!(err.to_string(), "unsupported store version 0");
    Ok(())
}
