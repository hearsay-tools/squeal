//! 032-1268. What ends the memory of the stored walks. After each of these the
//! next listing leaves the rows that it leaves without any memory.
use super::{
    super::super::own,
    peers::{at_commit, store},
    sequence::rows,
    *,
};
use rusqlite::types::Value as Sql;

const MINE: &str = "SELECT count(*) FROM test_file_imports WHERE key='a3'";
type Event = fn(&mut Store, &mut Inventory, &mut Inventory);

/// `a` lists again after the event. `b` has the lists, so only the memory of
/// the walks tells `a` of its own.
fn after(event: Event, remembers: bool) -> Vec<Vec<Vec<Sql>>> {
    let mut store = store();
    let (mut a, mut b) = (at_commit("a", 6, 2), at_commit("b", 6, 2));
    store.publish(&a);
    store.publish(&b);
    a.at += 1;
    store.publish(&a);
    assert_eq!(store.count(MINE), 1);
    event(&mut store, &mut a, &mut b);
    if !remembers {
        forget();
    }
    a.at += 1;
    store.publish(&a);
    let tables = [
        "test_file_imports",
        "test_file_list_walks",
        "test_files",
        "test_file_keys",
    ];
    tables
        .map(|t| rows(&store.db, &format!("SELECT * FROM {t} ORDER BY 1,2,3")))
        .into()
}

fn same_as_without_a_memory(event: Event) {
    let found = after(event, true);
    assert!(found == after(event, false));
    let mine = |row: &&Vec<Sql>| row[2] == Sql::Text("a3".into());
    assert_eq!(found[0].iter().filter(mine).count(), 1);
}

#[test]
fn another_process_deletes_the_walk() {
    same_as_without_a_memory(|store, _, _| {
        let sql = "DELETE FROM test_file_imports WHERE key='a3'";
        assert_eq!(store.other.execute(sql, []).unwrap(), 1);
    });
}

#[test]
fn another_process_stores_another_walk_at_the_key() {
    same_as_without_a_memory(|store, _, _| {
        let sql = "UPDATE test_file_imports SET imports=x'00' WHERE key='a3'";
        assert_eq!(store.other.execute(sql, []).unwrap(), 1);
    });
}

#[test]
fn a_whole_clean_up_deletes_the_walk_while_the_keys_are_withdrawn() {
    same_as_without_a_memory(|store, _, b| {
        let tx = store.db.transaction().unwrap();
        results::invalidate(&tx, "a", None).unwrap();
        assert!(results::settle(&tx, "a").unwrap());
        tx.commit().unwrap();
        mirror::age();
        b.at += 1;
        store.publish(b);
        assert_eq!(store.count(MINE), 0);
    });
}

#[test]
fn a_clean_up_of_one_key_deletes_the_walk_and_the_key_comes_back() {
    same_as_without_a_memory(|store, a, _| {
        rekey(a, 3, "an edit");
        store.publish(a);
        assert_eq!(store.count(MINE), 0);
        rekey(a, 3, "a3");
    });
}

#[test]
fn a_removed_worktree_comes_back_at_its_path() {
    same_as_without_a_memory(|store, _, b| {
        let sql = "DELETE FROM test_file_keys WHERE worktree_id='a'";
        assert_eq!(store.db.execute(sql, []).unwrap(), 6);
        own::gone("a");
        mirror::age();
        b.at += 1;
        store.publish(b);
        assert_eq!(store.count(MINE), 0);
    });
}

/// The real writer. A first part stored the walk, and nothing else, and it is
/// rolled back: no list moved, so only the new connection ends the memory.
#[test]
fn a_walk_that_was_rolled_back_is_stored_by_the_next_listing() {
    use crate::{
        journal::queue::Request,
        scratch::Scratch,
        writer::{Job, Priority, Writers},
    };
    use std::{fs, os::unix::fs::PermissionsExt};
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let writers = Writers::open(&Scratch::initialize(&root).unwrap()).unwrap();
    let writer = writers.writer(squeal_store::StoreKind::Main);
    let job = |inv: &Arc<Inventory>, fail: bool| {
        let inv = inv.clone();
        Request::new(Job::new("a", Priority::Reconcile, move |tx| {
            if fail {
                inv.prepare(tx, 0, parts::far())?;
            } else {
                inv.replace(tx)?;
            }
            let sql = "SELECT count(*) FROM test_file_imports WHERE key=?";
            let key = inv.files[&file(3)].key.as_ref();
            let walks: i64 = tx.query_row(sql, [key], |r| r.get(0))?;
            assert_eq!(walks, 1);
            if fail {
                return Err(rusqlite::Error::InvalidQuery);
            }
            Ok(())
        }))
        .wait(&writer)
    };
    let mut old = at_commit("a", 6, 2);
    rekey(&mut old, 3, "before");
    job(&Arc::new(old), false).unwrap();
    let new = Arc::new(at_commit("a", 6, 2));
    job(&new, true).unwrap_err();
    job(&new, false).unwrap();
    writers.close().unwrap();
}
