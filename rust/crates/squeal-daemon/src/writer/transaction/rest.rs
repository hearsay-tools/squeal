//! What the writer knew about the rows outlives its clean-up (032-616). The
//! trust ends when another one could have written: another connection did, or
//! the store's file is not the one that the writer left.
use super::*;

pub struct Trust(Option<i64>, Option<Epoch>);

/// Which file the store is, and its last change.
#[derive(PartialEq)]
pub struct File([i64; 7]);
impl File {
    pub fn of(db: &Connection) -> Option<Self> {
        use std::os::unix::fs::MetadataExt;
        let m = std::fs::symlink_metadata(db.path()?).ok()?;
        let (mtime, ctime) = ([m.mtime(), m.mtime_nsec()], [m.ctime(), m.ctime_nsec()]);
        let [dev, ino, size] = [m.dev(), m.ino(), m.size()].map(|n| n as i64);
        Some(Self([
            dev, ino, size, mtime[0], mtime[1], ctime[0], ctime[1],
        ]))
    }
}

impl Fence {
    /// Drops all that was read, before the writer's clean-up. The return says
    /// which rows are trusted, at which version of the writer's connection.
    pub fn rest(&self, db: &Connection) -> Trust {
        // The version first: a write after it moves it, and `sample` sees
        // each one before it.
        let version = data_version(db);
        #[cfg(test)]
        tests::at(tests::Step::Sample);
        let trusted = version.and_then(|_| self.sample());
        self.invalidate();
        Trust(version, trusted.map(|epoch| epoch.rested()))
    }

    /// A clean-up is no write, but it moves the observer (032-616). Only a
    /// write of another connection moves the writer's own version: then nothing
    /// is trusted. The order is that of `commit`.
    pub fn rested(&self, db: &Connection, Trust(version, trusted): Trust) {
        let mut state = self.observer.lock().unwrap();
        let (observer, last, epoch) = &mut *state;
        *last = data_version(observer);
        *epoch = trusted
            .filter(|_| last.is_some() && data_version(db) == version)
            .map(Arc::new)
            .unwrap_or_default();
    }
}

#[cfg(test)]
pub(super) mod tests;
