use super::*;
use squeal_lint::store::{LintBackend, LintBatch, LintQuery};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Default)]
struct Unavailable {
    reads: AtomicUsize,
    writes: AtomicUsize,
}
impl LintBackend for Unavailable {
    fn snapshot(&self, _: LintQuery<'_>) -> rusqlite::Result<()> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        Err(rusqlite::Error::InvalidQuery)
    }
    fn commit(&self, _: LintBatch) -> rusqlite::Result<()> {
        self.writes.fetch_add(1, Ordering::SeqCst);
        Err(rusqlite::Error::InvalidQuery)
    }
}

#[test]
fn cache_errors_do_not_disable_in_memory_reuse() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut ox = OxlintProvider::new(mock(root, "echo call >> attempts; echo a.ts"));
    let cache = Arc::new(Unavailable::default());
    ox.use_lint_backend(cache.clone());
    ox.open(ObjectFormat::Sha1).unwrap();
    for _ in 0..2 {
        assert!(ox.inputs(&["a.ts".into()]).unwrap().contains_key("a.ts"));
    }
    assert_eq!(cache.reads.load(Ordering::SeqCst), 1);
    assert_eq!(cache.writes.load(Ordering::SeqCst), 2);
    assert_eq!(fs::read_to_string(root.join("attempts")).unwrap(), "call\n");
}
