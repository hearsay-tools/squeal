//! 032-560: a first part says nothing of the tests it does not have.
use super::{mirror::*, *};

fn some(worktree: &str, files: &[usize], key: &str) -> Inventory {
    let mut inv = listing(worktree, 4);
    inv.files
        .retain(|f, _| files.iter().any(|&i| *f == file(i)));
    inv.files
        .values_mut()
        .for_each(|r| r.key = Some(key.into()));
    inv.partial = true;
    inv
}

#[test]
fn a_first_part_leaves_every_other_row_as_it_was() {
    let mut store = Store::new();
    let mut whole = listing("a", 4);
    let env = whole.projects["app"].hash.clone();
    let mut other = listing("a", 0);
    let project = other.projects.remove("app").unwrap();
    whole.projects.insert("other".into(), project);
    store.publish(&whole);
    let failed = "failed-runners.a";
    let put = "INSERT INTO meta(key,value) VALUES (?,'kept')";
    store.db.execute(put, [failed]).unwrap();

    for n in [1, 2] {
        let own = "INSERT INTO test_file_own_walks SELECT worktree_id,project,path,key,'v',1 FROM test_file_keys WHERE path=?";
        store.db.execute(own, [&file(n).path]).unwrap();
    }

    let mut part = some("a", &[1], "new");
    part.projects.get_mut("app").unwrap().hash = "moved".into();
    let tx = store.db.transaction().unwrap();
    let (removed, dirty) = part.replace_tracked(&tx).unwrap();
    assert_eq!((removed, dirty), (vec![], vec![file(1)]));
    assert!(part.sweep(&tx).unwrap().is_none());
    tx.commit().unwrap();

    assert_eq!(store.count("SELECT count(*) FROM test_file_keys"), 4);
    let same = "SELECT count(*) FROM test_file_keys WHERE key='k'||substr(path,2)";
    assert_eq!(store.count(same), 3);
    assert_eq!(
        store.count("SELECT count(*) FROM test_file_keys WHERE key='new'"),
        1
    );
    let walks = "SELECT count(*) FROM test_file_imports WHERE key<>'new'";
    assert_eq!(store.count(walks), 4, "even the walk of the old key");
    let own = "SELECT count(*) FROM test_file_own_walks";
    assert_eq!(store.count(own), 1);
    let project = "SELECT count(*) FROM worktree_environment_hashes";
    assert_eq!(store.count(project), 2);
    let kept = format!("SELECT count(*) FROM meta WHERE key='{failed}'");
    assert_eq!(store.count(&kept), 1);

    // The whole listing after it takes away what is gone.
    let mut whole = listing("a", 3);
    whole.projects.get_mut("app").unwrap().hash = env;
    store.publish(&whole);
    assert_eq!(store.count("SELECT count(*) FROM test_file_keys"), 3);
    assert_eq!(store.count(same), 3);
    assert_eq!(store.count(project), 1);
    assert_eq!(store.count(&kept), 0);
}
