//! Rows that a job or a hook is about to read, read ahead of it by several
//! threads (032-714). SQLite reads one page after the other, and a disk answers
//! many reads at once. This only fills the memory of the operating system.
use super::database::snapshot_until;
use crate::scratch::Scratch;
use rusqlite::{Transaction, params, types::Value};
use squeal_store::StoreKind;
use std::{
    io,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

/// More were not faster on the disks that were measured.
const READERS: usize = 8;
/// To get the store.
const OPEN: Duration = Duration::from_secs(5);

/// The rows of one worktree in one store.
pub(crate) struct Ahead {
    pub store: StoreKind,
    /// The first and last name of each part that one reader takes at a time.
    /// `?` is the worktree. Only this is read before the readers begin.
    pub parts: &'static str,
    /// Touches each row of a part, and counts them first. `?` are the worktree
    /// and the two names. `count(*)` alone can be answered from an index.
    pub rows: &'static str,
}

impl Ahead {
    /// Returns when all is read, or soon after `ended`: how many rows. Their
    /// content goes nowhere.
    pub(crate) fn read(
        &self,
        scratch: &Scratch,
        worktree: &str,
        ended: &AtomicBool,
    ) -> io::Result<i64> {
        let parts = self.snapshot(scratch, |db| {
            let mut parts = db.prepare(self.parts)?;
            let parts = parts.query_map([worktree], |r| Ok((r.get(0)?, r.get(1)?)))?;
            parts.collect::<rusqlite::Result<Vec<(Value, Value)>>>()
        })?;
        let next = AtomicUsize::new(0);
        let some = || {
            self.snapshot(scratch, |db| {
                let mut rows = db.prepare(self.rows)?;
                let mut read = 0;
                while !ended.load(Ordering::Relaxed)
                    && let Some((first, last)) = parts.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    read +=
                        rows.query_row(params![worktree, first, last], |r| r.get::<_, i64>(0))?;
                }
                Ok(read)
            })
        };
        thread::scope(|scope| {
            let others = 1..READERS.min(parts.len());
            // Without a thread the others read more.
            let others: Vec<_> = others
                .filter_map(|_| thread::Builder::new().spawn_scoped(scope, some).ok())
                .collect();
            let mine = some()?;
            others.into_iter().try_fold(mine, |read, other| {
                Ok(read + other.join().map_err(|_| io::ErrorKind::Other)??)
            })
        })
    }

    fn snapshot<T>(
        &self,
        scratch: &Scratch,
        read: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<T>,
    ) -> io::Result<T> {
        snapshot_until(scratch, self.store, Instant::now() + OPEN, read)
    }
}
