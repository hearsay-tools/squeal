//! Observe the real Slow dispatch on its calling thread. Only contention by
//! that operation releases Fast's Git child. Neither timeout nor cancellation
//! may have acquired entry, even briefly.
use std::{cell::Cell, fs, path::PathBuf};

thread_local! {
    static RELEASE: Cell<Option<PathBuf>> = const { Cell::new(None) };
    static MARK: Cell<Option<PathBuf>> = const { Cell::new(None) };
    static GRANTS: Cell<usize> = const { Cell::new(0) };
}

pub(super) fn begin() {
    GRANTS.set(0);
}

pub(super) fn arm(release: PathBuf, mark: PathBuf) {
    assert_eq!(GRANTS.get(), 0);
    RELEASE.set(Some(release));
    MARK.set(Some(mark));
}

pub(in crate::launch) fn observe(result: &Result<(), fs::TryLockError>) {
    match result {
        Err(fs::TryLockError::WouldBlock) => {
            if let Some(release) = RELEASE.take() {
                fs::write(release, []).unwrap();
            }
        }
        Ok(()) => {
            GRANTS.set(GRANTS.get() + 1);
            if let Some(mark) = MARK.take() {
                assert!(RELEASE.take().is_none(), "Slow did not contend during Git");
                assert!(!mark.try_exists().unwrap(), "Slow overtook Fast's clear");
            }
        }
        Err(fs::TryLockError::Error(_)) => {}
    }
}

pub(super) fn finished() {
    assert_eq!(GRANTS.get(), 1);
    assert!(MARK.take().is_none());
}
