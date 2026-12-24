//! The SHA-1 of the files whose bytes a key step read and proved (032-600).
use super::HashMap;
use crate::{paths::PathId, revision::Record};
use std::{
    cell::RefCell,
    time::{SystemTime, UNIX_EPOCH},
};

/// A file that was written later than this before its bytes were read may have
/// been written once more with the same times.
const RECENT_MS: f64 = 2000.0;

#[derive(Default)]
pub(super) struct Sums(RefCell<HashMap<PathId, (Record, String)>>);

impl Sums {
    /// `record` is the ledger's, and the file on the disk has its times now.
    pub fn get(&self, id: PathId, record: &Record) -> Option<String> {
        let sums = self.0.borrow();
        let (known, sha1) = sums.get(&id)?;
        (known == record).then(|| sha1.clone())
    }
    pub fn keep(&self, id: PathId, record: &Record, sha1: &str) {
        let known = (record.clone(), sha1.to_owned());
        self.0.borrow_mut().insert(id, known);
    }
    pub fn retain(&self, stands: impl Fn(PathId) -> bool) {
        self.0.borrow_mut().retain(|&id, _| stands(id));
    }
}

/// Whether the times of a file prove its bytes, which were read at `at`. The
/// ctime counts as well: a copy or a checkout can give a file an old mtime. A
/// time in the future proves nothing.
pub(super) fn settled(record: &Record, at: f64) -> bool {
    let stat = &record.stat;
    stat.ctime_ms >= 0.0 && at - stat.mtime_ms.max(stat.ctime_ms) >= RECENT_MS
}

pub(super) fn now() -> f64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let at = since.map_or(0.0, |t| t.as_secs_f64() * 1000.0);
    #[cfg(test)]
    let at = at + tests::AHEAD.get();
    at
}

#[cfg(test)]
pub(super) mod tests;
