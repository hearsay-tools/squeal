//! Observe the real Slow dispatch on its calling thread. Only contention by
//! that operation releases Fast's Git child. Neither timeout nor cancellation
//! may have acquired entry, even briefly.
use std::{cell::Cell, fs, io::Write, path::PathBuf};

thread_local! {
    static RELEASE: Cell<Option<fs::File>> = const { Cell::new(None) };
    static MARK: Cell<Option<PathBuf>> = const { Cell::new(None) };
    static GRANTS: Cell<usize> = const { Cell::new(0) };
}

pub(super) fn begin() {
    GRANTS.set(0);
}

pub(super) fn arm(release: fs::File, mark: PathBuf) {
    assert_eq!(GRANTS.get(), 0);
    RELEASE.set(Some(release));
    MARK.set(Some(mark));
}

pub(in crate::launch) fn observe(result: &Result<(), fs::TryLockError>) {
    match result {
        Err(fs::TryLockError::WouldBlock) => {
            if let Some(mut release) = RELEASE.take() {
                eprintln!(
                    "Slow contended, releasing Git after {} grants",
                    GRANTS.get()
                );
                release.write_all(b"release\n").unwrap();
            }
        }
        Ok(()) => {
            GRANTS.set(GRANTS.get() + 1);
            if let Some(mark) = MARK.take() {
                let present = mark.try_exists().unwrap();
                eprintln!("Slow entry grant {}, mark present: {present}", GRANTS.get());
                assert!(RELEASE.take().is_none(), "Slow did not contend during Git");
                assert!(!present, "Slow overtook Fast's clear");
            }
        }
        Err(fs::TryLockError::Error(_)) => {}
    }
}

pub(super) fn finished() {
    assert_eq!(GRANTS.get(), 1);
    assert!(MARK.take().is_none());
}
