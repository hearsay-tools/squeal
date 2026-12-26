use super::*;
use std::cell::Cell;

// One test thread, snapshot setup only. No fault can reach the writer.
thread_local! {
    static FAULT: Cell<Option<i32>> = const { Cell::new(None) };
    static STUCK: Cell<bool> = const { Cell::new(false) };
    static PINS: Cell<usize> = const { Cell::new(0) };
}

fn failure(code: i32) -> Error {
    Error::SqliteFailure(ffi::Error::new(code), None)
}

pub(in super::super) fn before_validate() -> io::Result<()> {
    PINS.set(PINS.get() + 1);
    if STUCK.get() {
        return Err(io::Error::other(failure(ffi::SQLITE_BUSY_RECOVERY)));
    }
    if let Some(code) = FAULT.take() {
        return Err(io::Error::other(failure(code)));
    }
    Ok(())
}

fn code(error: io::Error) -> i32 {
    error
        .into_inner()
        .unwrap()
        .downcast::<Error>()
        .unwrap()
        .sqlite_error()
        .unwrap()
        .extended_code
        .get()
}

#[test]
fn only_recovery_before_callback_can_retry() {
    let (_tmp, scratch, _db) = fixture();
    let kind = StoreKind::Main;
    let end = Instant::now() + Duration::from_secs(5);
    FAULT.set(Some(ffi::SQLITE_BUSY_RECOVERY));
    let bare = snapshot(&scratch, kind, |_| Ok(())).unwrap_err();
    assert_eq!(code(bare), ffi::SQLITE_BUSY_RECOVERY);
    assert_eq!(PINS.take(), 1);

    for fault in [
        ffi::SQLITE_BUSY,
        ffi::SQLITE_LOCKED,
        ffi::SQLITE_PROTOCOL,
        ffi::SQLITE_BUSY_SNAPSHOT,
    ] {
        FAULT.set(Some(fault));
        let error = snapshot_until(&scratch, kind, end, |_| -> Result<()> {
            panic!("unexpected callback")
        })
        .unwrap_err();
        assert_eq!(code(error), fault);
        assert_eq!(PINS.take(), 1);
    }

    FAULT.set(Some(ffi::SQLITE_BUSY_RECOVERY));
    let mut calls = 0;
    let error = snapshot_until(&scratch, kind, end, |_| {
        calls += 1;
        Err::<(), _>(failure(ffi::SQLITE_BUSY_RECOVERY))
    })
    .unwrap_err();
    assert_eq!(code(error), ffi::SQLITE_BUSY_RECOVERY);
    assert_eq!((PINS.take(), calls), (2, 1));
}

#[test]
fn zero_budget_on_recovery_reports_the_failed_pin_without_reading() {
    let (_tmp, scratch, _db) = fixture();
    FAULT.set(Some(ffi::SQLITE_BUSY_RECOVERY));
    let mut calls = 0;
    let error = snapshot_until(&scratch, StoreKind::Main, Instant::now(), |_| {
        calls += 1;
        Ok(())
    })
    .unwrap_err();
    assert_eq!((PINS.take(), calls), (1, 0));
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    for field in [
        "store.sqlite",
        "stage=validate",
        "sqlite=261",
        "attempts=1",
        "elapsed=",
        "budget=0",
    ] {
        assert!(error.to_string().contains(field), "{error}");
    }
}

#[test]
fn genuine_exclusive_lock_and_incompatible_schema_fail_at_first_pin() {
    let (_tmp, scratch, db) = fixture();
    let end = Instant::now() + Duration::from_secs(5);
    let check = || {
        snapshot_until(&scratch, StoreKind::Main, end, |_| -> Result<()> {
            panic!("unexpected callback")
        })
        .unwrap_err()
    };
    db.execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE")
        .unwrap();
    assert_eq!(code(check()), ffi::SQLITE_BUSY);
    assert_eq!(PINS.take(), 1);
    db.execute_batch("ROLLBACK; PRAGMA user_version=9").unwrap();
    drop(db);
    assert_eq!(check().kind(), io::ErrorKind::InvalidData);
    assert_eq!(PINS.take(), 1);
}

#[test]
fn persistent_recovery_uses_the_local_cap() {
    let (_tmp, scratch, _db) = fixture();
    let end = Instant::now() + Duration::from_secs(5);
    STUCK.set(true);
    let error = snapshot_until(&scratch, StoreKind::Main, end, |_| -> Result<()> {
        panic!("unexpected callback")
    })
    .unwrap_err();
    STUCK.set(false);
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    assert!(error.to_string().contains("budget=50ms"), "{error}");
    assert!(
        error
            .to_string()
            .contains(&format!("attempts={} ", PINS.take()))
    );
}

#[test]
fn journal_can_sync_again_after_wal_recovery() -> io::Result<()> {
    use crate::{journal::Journal, writer::Writers};
    use squeal_engine::assembly::Registration;
    use squeal_worktree::WorktreeEnv;

    let (root, scratch, db) = fixture();
    drop(db);
    let writers = Writers::open(&scratch)?;
    let writer = writers.writer(StoreKind::Main);
    let temp = tempfile::tempdir()?;
    let env = WorktreeEnv::new(
        root.path().canonicalize()?,
        temp.path().into(),
        temp.path().into(),
        "/usr/bin/git".into(),
        Some("/usr/bin/true".into()),
        Default::default(),
    )?;
    let reg = Registration::new(env, "/unused".into(), "alpha".into());
    FAULT.set(Some(ffi::SQLITE_BUSY_RECOVERY));
    let mut owner = Journal::start(&scratch, &writer, reg, 0, 100)?;
    assert!(FAULT.get().is_none());
    PINS.set(0);
    FAULT.set(Some(ffi::SQLITE_BUSY_RECOVERY));
    assert!(!owner.refresh_shared().unwrap());
    assert_eq!(PINS.take(), 2);
    assert!(!owner.refresh_shared().unwrap());
    assert_eq!(PINS.take(), 1);
    FAULT.set(Some(ffi::SQLITE_BUSY));
    assert_eq!(code(owner.refresh_shared().unwrap_err()), ffi::SQLITE_BUSY);
    assert_eq!(
        owner.sync_shared().unwrap_err().to_string(),
        "journal needs recovery"
    );
    owner.retire()?;
    writers.close()
}

#[test]
fn hook_retries_open_only_inside_its_deadline() {
    let (_tmp, scratch, db) = fixture();
    let kind = StoreKind::Main;
    for fault in [ffi::SQLITE_BUSY_RECOVERY, ffi::SQLITE_BUSY] {
        FAULT.set(Some(fault));
        let error = hook_until(Instant::now() + Duration::from_secs(2), || {
            snapshot(&scratch, kind, |_| Err::<(), _>(failure(fault)))
        })
        .unwrap_err();
        assert_eq!(PINS.take(), 2);
        assert_eq!(code(error), fault);
    }
    db.execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE")
        .unwrap();
    let store = Database::new(&scratch, kind).unwrap();
    let err = hook_until(Instant::now() + Duration::from_secs(2), || {
        store.writer(true)
    })
    .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
    assert!(err.to_string().contains("sqlite=5"), "{err}");
    assert!(err.to_string().contains("budget=1s"), "{err}");
    let err = hook_until(Instant::now(), || {
        snapshot(&scratch, kind, |_| -> Result<()> {
            panic!("expired hook read")
        })
    })
    .unwrap_err();
    assert_eq!(PINS.take(), 1);
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
    assert!(err.to_string().contains("budget=0"), "{err}");
    assert_eq!(code(store.writer(true).unwrap_err()), ffi::SQLITE_BUSY);
}
