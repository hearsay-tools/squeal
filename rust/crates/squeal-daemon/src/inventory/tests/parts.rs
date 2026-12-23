use super::{walks::*, *};
use std::time::{Duration, Instant};

pub(super) fn far() -> Instant {
    Instant::now() + Duration::from_secs(60)
}
/// Keys whose walk no reader can find.
const DANGLING: &str = "SELECT count(*) FROM test_file_keys k WHERE NOT EXISTS
    (SELECT 1 FROM test_file_imports i WHERE i.key=k.key AND i.project=k.project AND i.path=k.path)";

#[test]
fn a_peer_that_prunes_between_the_parts_leaves_no_key_without_its_walk() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    let (a, b) = (view("a", "one", "a"), view("b", "two", "b"));
    assert_eq!(a.prepare(&tx, 0, far()).unwrap(), None);
    assert_eq!(b.prepare(&tx, 0, far()).unwrap(), None);
    assert_eq!(count(&tx, "SELECT count(*) FROM test_file_imports"), 2);
    // No key names either walk yet. The peer ends first and prunes both that
    // are not its own.
    b.replace_tracked(&tx).unwrap();
    b.sweep_all(&tx).unwrap();
    let left = "SELECT count(*) FROM test_file_imports WHERE key='one'";
    assert_eq!(count(&tx, left), 0);
    a.replace_tracked(&tx).unwrap();
    assert_eq!(count(&tx, left), 1);
    a.sweep_all(&tx).unwrap();
    assert_eq!(count(&tx, "SELECT count(*) FROM test_file_keys"), 2);
    assert_eq!(count(&tx, DANGLING), 0);
}

#[test]
fn a_stop_between_the_parts_leaves_the_old_keys_and_no_trusted_list() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    view("a", "old", "a").replace(&tx).unwrap();
    let mut next = view("a", "new", "b");
    next.files.get_mut(&file()).unwrap().paths = r#"["b","t"]"#.into();
    next.prepare(&tx, 0, far()).unwrap();
    let old = "SELECT count(*) FROM test_file_keys WHERE worktree_id='a' AND key='old'";
    assert_eq!(count(&tx, old), 1);
    assert_eq!(count(&tx, DANGLING), 0);
    // Readers trust a list by its producer's own key.
    let trusted = "SELECT count(*) FROM test_files t JOIN test_file_keys k
        ON k.worktree_id=t.updated_by AND k.project=t.project AND k.path=t.path";
    assert_eq!(count(&tx, trusted), 0);
    next.replace_tracked(&tx).unwrap();
    assert_eq!(count(&tx, trusted), 1);
    assert_eq!(count(&tx, old), 0);
}

#[test]
fn a_part_ends_at_its_time_and_the_next_goes_on() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    let mut inv = view("a", "k", "a");
    let mut more = view("a", "k", "a");
    let row = more.files.remove(&file()).unwrap();
    inv.files.insert(TestFileRef::new("app", "u"), row);
    let past = Instant::now();
    assert_eq!(inv.prepare(&tx, 0, past).unwrap(), Some(1));
    assert_eq!(count(&tx, "SELECT count(*) FROM test_files"), 1);
    assert_eq!(inv.prepare(&tx, 1, past).unwrap(), None);
    assert_eq!(count(&tx, "SELECT count(*) FROM test_files"), 2);
    inv.tentative = true;
    assert_eq!(inv.prepare(&tx, 0, past).unwrap(), None);
    assert!(inv.sweep(&tx).unwrap().is_none());
}
