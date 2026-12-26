//! 032-777. How long a test file ran last in any worktree of the clone, at any
//! key. A new worktree orders and packs its background by these times until
//! its own runs give better ones. A time says nothing of the file's result.
use super::*;
use std::sync::Arc;

type Read = dyn Fn(&[TestFileRef]) -> io::Result<HashMap<TestFileRef, u64>> + Send + Sync;

#[derive(Default)]
pub(super) struct Times {
    read: Option<Arc<Read>>,
    /// None: asked, and no worktree has one.
    found: HashMap<FileId, Option<u64>>,
}
impl Times {
    pub fn get(&self, id: FileId) -> Option<u64> {
        self.found.get(&id).copied().flatten()
    }
}

impl WorktreeEngine {
    pub fn clone_times(
        &mut self,
        read: impl Fn(&[TestFileRef]) -> io::Result<HashMap<TestFileRef, u64>> + Send + Sync + 'static,
    ) {
        self.times.read = Some(Arc::new(read));
    }

    /// Each file without a time of its own is looked up once. A failed read
    /// costs only the order, and the next publication asks again.
    pub(super) fn read_times(&mut self, next: &Inventory) {
        let Some(read) = &self.times.read else {
            return;
        };
        let own = |f: &TestFileRef| {
            self.outcomes
                .known(&self.ledger, f)
                .and_then(plan::duration)
        };
        let (ids, files): (Vec<_>, Vec<_>) = next
            .files(&self.ledger)
            .filter(|(id, f)| !self.times.found.contains_key(id) && own(f).is_none())
            .unzip();
        if files.is_empty() {
            return;
        }
        if let Ok(times) = read(&files) {
            let of = files.iter().map(|f| times.get(f).copied());
            self.times.found.extend(ids.into_iter().zip(of));
        }
    }
}
