//! A new store whose creation was cut off (032-703): it is made again, and what
//! holds something is never taken for one.
use super::*;
use crate::disk;
use rusqlite::{OpenFlags, TransactionBehavior};
use std::{
    env,
    os::unix::process::ExitStatusExt,
    path::{Path, PathBuf},
    process::Command,
    thread,
};

const CHILD: &str = "SQUEAL_TEST_CREATION";

pub(super) fn live() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    crate::common::git(&root, &["init", "-q"]);
    Scratch::ensure_live(&root).unwrap();
    (tmp, root)
}

/// Every store opens, takes a row and keeps it. False: one was refused.
pub(super) fn works(root: &Path) -> bool {
    let scratch = Scratch::ensure_live(root).unwrap();
    let Ok(writers) = Writers::open(&scratch) else {
        return false;
    };
    for kind in StoreKind::ALL {
        let job = insert("A", Priority::Edit, "row");
        assert_eq!(committed(writers.writer(kind).submit(job).unwrap()), 1);
    }
    writers.close().unwrap();
    StoreKind::ALL.into_iter().all(|k| has(root, k, "row"))
}

pub(super) fn has(root: &Path, kind: StoreKind, key: &'static str) -> bool {
    let scratch = Scratch::open_live(root).unwrap();
    let sql = "SELECT count(*) FROM meta WHERE key=?";
    let rows = snapshot(&scratch, kind, |tx| {
        tx.query_row(sql, [key], |r| r.get::<_, i64>(0))
    });
    rows.unwrap() == 1
}

fn plain(path: &Path) -> Connection {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE).unwrap()
}

pub(super) struct Ended(std::process::Output);
impl Ended {
    #[track_caller]
    pub fn ok(&self) {
        let said = String::from_utf8_lossy(&self.0.stderr);
        assert!(self.0.status.success(), "{}: {said}", self.0.status);
        // An empty selection is a success for the test runner too.
        let out = String::from_utf8_lossy(&self.0.stdout);
        assert!(out.contains("1 passed"), "{out}");
    }
}

/// This very test again, in a process of its own.
pub(super) fn child(root: &Path, kill: Option<usize>) -> Ended {
    let name = thread::current().name().unwrap().to_owned();
    let mut command = Command::new(env::current_exe().unwrap());
    command.args(["--exact", &name, "--nocapture"]);
    command.env(CHILD, root);
    command.env("KILL", kill.map(|n| n.to_string()).unwrap_or_default());
    Ended(command.output().unwrap())
}

/// The folder a child is asked to make the stores in, written down from here on.
pub(super) fn asked() -> Option<Scratch> {
    let root = PathBuf::from(env::var_os(CHILD)?);
    let scratch = Scratch::open_live(&root).unwrap();
    disk::watch(env::var("KILL").unwrap().parse().ok());
    Some(scratch)
}

#[test]
fn a_kill_before_any_write_of_the_creation_leaves_a_store_that_the_next_start_takes() {
    if let Some(scratch) = asked() {
        Writers::open(&scratch).unwrap().close().unwrap();
        return;
    }
    let mut refused = vec![];
    for n in 0.. {
        let (_tmp, root) = live();
        let ended = child(&root, Some(n));
        let status = ended.0.status;
        if status.success() {
            ended.ok();
            assert!(n > 20, "the kills reach through all three stores: {n}");
            break;
        }
        assert_eq!(status.signal(), Some(libc::SIGKILL), "{n}: {status}");
        if !works(&root) {
            refused.push(n);
        }
    }
    assert!(refused.is_empty(), "refused after a kill at {refused:?}");
}

/// As the daemon of an earlier beta left it.
#[test]
fn a_store_with_its_first_page_only_is_completed() {
    for kind in StoreKind::ALL {
        let (_tmp, root) = live();
        let scratch = Scratch::open_live(&root).unwrap();
        let path = scratch.database(kind).unwrap();
        let db = plain(&path);
        db.execute_batch("PRAGMA auto_vacuum=INCREMENTAL; PRAGMA journal_mode=WAL")
            .unwrap();
        drop(db);
        assert_eq!(path.metadata().unwrap().len(), 4096);
        assert!(works(&root), "{kind:?}");
    }
}

#[test]
fn a_store_that_holds_something_is_never_made_again() {
    type Damage = fn(&Path);
    let sql = |path: &Path, sql: &str| plain(path).execute_batch(sql).unwrap();
    let damages: [(&str, Damage); 6] = [
        ("version", |p| {
            plain(p).execute_batch("PRAGMA user_version=0").unwrap();
        }),
        ("no first page", |p| zero(p, 0, 4096)),
        ("no table list", |p| zero(p, 100, 4096 - 100)),
        ("no later page", |p| zero(p, 4096, usize::MAX)),
        ("cut to one page", |p| {
            fs::OpenOptions::new()
                .write(true)
                .open(p)
                .unwrap()
                .set_len(4096)
                .unwrap();
        }),
        ("the first page of an empty store", |p| {
            let new = p.with_extension("new");
            fs::write(&new, []).unwrap();
            let make = "PRAGMA auto_vacuum=INCREMENTAL; PRAGMA journal_mode=WAL";
            plain(&new).execute_batch(make).unwrap();
            let mut bytes = fs::read(p).unwrap();
            bytes[..4096].copy_from_slice(&fs::read(&new).unwrap());
            fs::write(p, bytes).unwrap();
        }),
    ];
    for (what, damage) in damages {
        for kind in StoreKind::ALL {
            let (_tmp, root) = live();
            assert!(works(&root));
            let path = Scratch::open_live(&root).unwrap().database(kind).unwrap();
            sql(&path, "PRAGMA wal_checkpoint(TRUNCATE)");
            damage(&path);
            let before = fs::read(&path).unwrap();
            let refused = Writers::open(&Scratch::open_live(&root).unwrap()).is_err();
            // Nothing at the start reads the later pages of a small table list.
            assert!(refused || what == "no later page", "{what}, {kind:?}");
            assert!(before == fs::read(&path).unwrap(), "{what}, {kind:?}");
        }
    }
}

fn zero(path: &Path, from: usize, len: usize) {
    let mut bytes = fs::read(path).unwrap();
    let to = from.saturating_add(len).min(bytes.len());
    bytes[from..to].fill(0);
    fs::write(path, bytes).unwrap();
}

/// Each waits for the lock of the other, and finds the tables made or makes them.
#[test]
fn another_release_can_make_the_stores_at_the_same_time() {
    const SCHEMA: &str = include_str!("../../../../../test/contracts/store/schema.sql");
    for _ in 0..40 {
        let (_tmp, root) = live();
        let scratch = Scratch::open_live(&root).unwrap();
        let path = scratch.database(StoreKind::Main).unwrap();
        thread::scope(|s| {
            s.spawn(|| {
                let mut db = plain(&path);
                db.busy_timeout(Duration::from_secs(5)).unwrap();
                db.execute_batch("PRAGMA auto_vacuum=INCREMENTAL").unwrap();
                // SQLite does not wait here: the other can hold the lock.
                while db.execute_batch("PRAGMA journal_mode=WAL").is_err() {
                    thread::yield_now();
                }
                let tx = db.transaction_with_behavior(TransactionBehavior::Immediate);
                let tx = tx.unwrap();
                let version = "SELECT user_version FROM pragma_user_version";
                if tx.query_row(version, [], |r| r.get::<_, i64>(0)).unwrap() == 0 {
                    let main = SCHEMA.split("-- database: ").nth(1).unwrap();
                    tx.execute_batch(main.split_once('\n').unwrap().1).unwrap();
                }
                tx.commit().unwrap();
            });
            let end = Instant::now() + Duration::from_secs(5);
            while let Err(e) = Writers::open(&scratch).and_then(Writers::close) {
                assert!(e.to_string().contains("locked"), "{e}");
                assert!(Instant::now() < end, "{e}");
            }
        });
        assert!(works(&root));
    }
}
