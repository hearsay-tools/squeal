#![cfg(feature = "daemon-allocator")]

use squeal_daemon::allocator;

squeal_daemon::install_daemon_allocator!();

#[test]
fn applied_to_the_running_allocator_and_purges_all_arenas() {
    let controls = allocator::controls().unwrap();
    eprintln!("{controls:?}");
    assert_eq!(controls.background_thread, cfg!(target_os = "linux"));
    assert_eq!(controls.dirty_decay_ms, 1000);
    let pages = std::hint::black_box(vec![1u8; 1024 * 1024]);
    drop(pages);
    allocator::purge().unwrap();
}

/// Runs `name` alone in a process of its own, with SQLite not yet in use.
#[cfg(target_os = "linux")]
fn alone(name: &str) -> bool {
    const CHILD: &str = "SQUEAL_TEST_ALLOCATOR";
    if std::env::var_os(CHILD).is_some() {
        return true;
    }
    let run = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("allocator::{name}"), "--nocapture"])
        .env(CHILD, "1")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success() && said.contains("1 passed"), "{run:?}");
    false
}

/// SQLite is C. Without its own setting it asks the C library, and musl's
/// allocator maps and unmaps memory all the time (032-1390).
#[test]
#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
fn sqlite_asks_the_same_allocator() {
    if !alone("sqlite_asks_the_same_allocator") {
        return;
    }
    allocator::for_sqlite().unwrap();
    let db = rusqlite::Connection::open_in_memory().unwrap();
    let asked = tikv_jemalloc_ctl::thread::allocatedp::read().unwrap();
    // SAFETY: a counter of this thread, which outlives it.
    let asked = || unsafe { asked.get() };
    let before = asked();
    db.execute_batch("CREATE TABLE t(x); INSERT INTO t VALUES (zeroblob(4000000))")
        .unwrap();
    assert!(asked() - before > 4_000_000, "{}", asked() - before);
    db.execute_batch("PRAGMA shrink_memory").unwrap();
    allocator::purge().unwrap();
}

/// An error, as with any other shortage, and the connection goes on.
#[test]
#[cfg(target_os = "linux")]
fn sqlite_is_told_when_there_is_no_memory() {
    if !alone("sqlite_is_told_when_there_is_no_memory") {
        return;
    }
    allocator::for_sqlite().unwrap();
    let db = rusqlite::Connection::open_in_memory().unwrap();
    let now = rustix::process::getrlimit(rustix::process::Resource::As);
    let low = rustix::process::Rlimit {
        current: Some(600 << 20),
        maximum: now.maximum,
    };
    rustix::process::setrlimit(rustix::process::Resource::As, low).unwrap();
    let ask = "SELECT length(CAST(zeroblob(900000000) AS TEXT))";
    let error = db.query_row(ask, [], |r| r.get::<_, i64>(0)).unwrap_err();
    rustix::process::setrlimit(rustix::process::Resource::As, now).unwrap();
    assert_eq!(
        error.sqlite_error_code(),
        Some(rusqlite::ErrorCode::OutOfMemory),
        "{error}"
    );
    let one: i64 = db.query_row("SELECT 1", [], |r| r.get(0)).unwrap();
    assert_eq!(one, 1);
}

#[test]
#[cfg(target_os = "linux")]
fn a_late_call_is_an_error() {
    if !alone("a_late_call_is_an_error") {
        return;
    }
    let _db = rusqlite::Connection::open_in_memory().unwrap();
    let error = allocator::for_sqlite().unwrap_err().to_string();
    assert!(error.contains("it was in use before"), "{error}");
}
