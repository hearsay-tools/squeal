//! `read_only::open_read_only`, `squeal ps`'s read (`openReadOnly` in `src/core/ps/work.ts`):
//! on a store without `-wal` and `-shm` it creates neither; beside a live WAL it still sees a
//! commit only the WAL holds; a WAL with frames and no `-shm` is refused; a later checkpoint into
//! the file is seen as a change.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{TempDir, load_store};
use rusqlite::Connection;
use squeal_store::StoreKind;
use squeal_store::read_only::{ReadOnlyRefusal, open_read_only};

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn wal_store(dir: &Path) -> PathBuf {
    let path = load_store(dir, StoreKind::Main);
    let conn = Connection::open(&path).unwrap();
    let mode: String = conn
        .pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))
        .unwrap();
    assert_eq!(mode, "wal");
    conn.close().unwrap();
    path
}

fn meta_count(conn: &Connection) -> i64 {
    conn.query_row("SELECT count(*) FROM meta", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn a_clean_store_is_read_without_creating_its_wal_or_shm() {
    let dir = TempDir::new("ro-clean");
    let path = wal_store(dir.path());
    let before = names(path.parent().unwrap());
    assert!(!sidecar(&path, "-wal").exists() && !sidecar(&path, "-shm").exists());
    let store = open_read_only(&path, 100).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(meta_count(store.connection()) > 0);
    assert!(!store.changed());
    store.close();
    assert_eq!(names(path.parent().unwrap()), before);
    // The plain read-only open this path avoids does create them.
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY;
    let plain = Connection::open_with_flags(&path, flags).unwrap();
    assert!(meta_count(&plain) > 0);
    assert!(sidecar(&path, "-shm").exists() || sidecar(&path, "-wal").exists());
    plain.close().unwrap();
}

#[test]
fn a_commit_only_the_wal_holds_is_read_beside_its_writer() {
    let dir = TempDir::new("ro-live");
    let path = wal_store(dir.path());
    let writer = Connection::open(&path).unwrap();
    writer.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
    let had = meta_count(&writer);
    writer
        .execute("INSERT INTO meta (key, value) VALUES ('ro-probe', 'x')", [])
        .unwrap();
    assert!(fs::metadata(sidecar(&path, "-wal")).unwrap().len() > 0);
    let store = open_read_only(&path, 100).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(meta_count(store.connection()), had + 1);
    assert!(
        !store.changed(),
        "a read beside a live WAL checks no file state"
    );
    store.close();
    writer.close().unwrap();
}

#[test]
fn a_wal_with_frames_and_no_shm_is_refused() {
    let dir = TempDir::new("ro-crash");
    let path = wal_store(dir.path());
    let writer = Connection::open(&path).unwrap();
    writer.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
    writer
        .execute("INSERT INTO meta (key, value) VALUES ('ro-probe', 'x')", [])
        .unwrap();
    // A crash: the files as the writer left them, without its `-shm`.
    let copy = dir.path().join("copy");
    fs::create_dir(&copy).unwrap();
    let copied = copy.join("store.sqlite");
    fs::copy(&path, &copied).unwrap();
    fs::copy(sidecar(&path, "-wal"), sidecar(&copied, "-wal")).unwrap();
    writer.close().unwrap();
    assert!(matches!(
        open_read_only(&copied, 100),
        Err(ReadOnlyRefusal::WalWithoutShm)
    ));
    assert!(!sidecar(&copied, "-shm").exists());
}

#[test]
fn a_checkpoint_during_an_immutable_read_is_a_change() {
    let dir = TempDir::new("ro-change");
    let path = wal_store(dir.path());
    let store = open_read_only(&path, 100).unwrap_or_else(|e| panic!("{e:?}"));
    let writer = Connection::open(&path).unwrap();
    writer
        .execute("INSERT INTO meta (key, value) VALUES ('ro-probe', 'x')", [])
        .unwrap();
    writer.close().unwrap();
    assert!(store.changed());
    store.close();
}

#[test]
fn refusals_name_what_typescript_names() {
    let dir = TempDir::new("ro-refuse");
    let missing = dir.path().join("none.sqlite");
    let Err(ReadOnlyRefusal::Unreadable(message)) = open_read_only(&missing, 100) else {
        panic!("a missing store opened");
    };
    assert_eq!(
        message,
        format!(
            "ENOENT: no such file or directory, stat '{}'",
            missing.display()
        )
    );
    let empty = dir.path().join("empty.sqlite");
    fs::write(&empty, "").unwrap();
    assert!(matches!(
        open_read_only(&empty, 100),
        Err(ReadOnlyRefusal::Schema(v)) if v == 0.0
    ));
    let garbage = dir.path().join("garbage.sqlite");
    fs::write(&garbage, "not a database, not at all".repeat(40)).unwrap();
    assert!(matches!(
        open_read_only(&garbage, 100),
        Err(ReadOnlyRefusal::Unreadable(m)) if m == "file is not a database"
    ));
}
