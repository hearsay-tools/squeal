//! 032-1221. One list per test file for all worktrees: who writes it when they
//! are at different commits.
use super::{
    super::super::{lists as lists_read, own, walks as walks_read},
    writers::{changes, prepare, trusted},
    *,
};

const MINUTE: i64 = 60_000;

/// With lists too long for the hooks that need all of them.
pub(super) fn store() -> Store {
    let store = Store::new();
    own::LIMITS.set((0, 0));
    store
}

/// A worktree at a commit of its own: other keys, and another list for `other`
/// of its files.
pub(super) fn at_commit(name: &str, n: usize, other: usize) -> Inventory {
    let mut inv = listing(name, n);
    for i in 0..n {
        let row = inv.files.get_mut(&file(i)).unwrap();
        row.key = Some(format!("{name}{i}"));
        if i < other {
            row.paths = format!(r#"["{name}","t{i}"]"#).into();
        }
    }
    inv
}
fn writer(store: &Store, i: usize) -> String {
    let sql = format!("SELECT updated_by FROM test_files WHERE path='t{i}'");
    store.db.query_row(&sql, [], |r| r.get(0)).unwrap()
}
fn hook(store: &Store, id: &str, at: i64) {
    let sql = "INSERT OR REPLACE INTO consumers VALUES (?1,'s','main',1,?2,NULL)";
    store.other.execute(sql, params![id, at]).unwrap();
}
/// `a` and `b` both had all lists, and `b` has them now.
fn pair(n: usize) -> (Store, Inventory, Inventory) {
    let mut store = store();
    let (a, b) = (at_commit("a", n, n / 2), at_commit("b", n, n / 2));
    store.publish(&a);
    store.publish(&b);
    assert_eq!((trusted(&store, "a"), trusted(&store, "b")), (0, n as i64));
    (store, a, b)
}

#[test]
fn listings_without_a_change_write_no_list() {
    lists_without_a_change(|_, _| ());
}
/// A quarter of them in a large project: the key has the graph of another
/// environment, or the file has no key, as nothing of it is ever saved.
#[test]
fn nor_do_they_of_files_without_a_binding() {
    lists_without_a_change(|i, row| {
        row.has_view = i % 4 != 1;
        if i % 4 == 2 {
            row.walk = None;
        }
        if i % 4 == 3 {
            (row.key, row.walk) = (None, None);
        }
    });
}

fn lists_without_a_change(of: fn(usize, &mut File)) {
    let mut store = store();
    let mut trees = ["a", "b", "c"].map(|name| at_commit(name, 40, 15));
    for tree in &mut trees {
        for i in 0..40 {
            of(i, tree.files.get_mut(&file(i)).unwrap());
        }
    }
    for tree in &trees {
        store.publish(tree);
    }
    let (mut rows, mut texts) = (0, 0);
    for round in 0..10 {
        for tree in &mut trees {
            tree.at += 1;
            if round % 3 == 2 {
                // A hook of another process: the mirror is lost.
                let sql = "INSERT OR REPLACE INTO meta VALUES ('x',?)";
                store.other.execute(sql, [tree.at]).unwrap();
            }
            TEXTS.take();
            prepare(&mut store, tree);
            texts += if tree.worktree == "c" {
                0
            } else {
                TEXTS.take()
            };
            rows += changes(&mut store, tree)[0];
        }
    }
    assert_eq!((rows, texts), (0, 0), "of 30 listings of 40 files");
    let of_c = "SELECT count(*) FROM test_files WHERE updated_by='c'";
    assert_eq!(store.count(of_c), 40);
}

/// An edit there hides all its keys until its next listing (032-1256).
#[test]
fn a_peer_that_waits_for_its_listing_keeps_its_lists() {
    let (mut store, mut a, _) = pair(6);
    squeal_store::withdrawn::hide(&store.db, false).unwrap();
    let tx = store.db.transaction().unwrap();
    assert!(results::invalidate(&tx, "b", None).unwrap());
    tx.commit().unwrap();
    for _ in 0..2 {
        a.at += 1;
        store.publish(&a);
        assert!((0..6).all(|i| writer(&store, i) == "b"));
    }
}

/// Withdrawn on this connection, so the mirror still knows who wrote the list.
#[test]
fn a_peer_that_loses_one_key_here_loses_that_list() {
    let (mut store, mut a, _) = pair(6);
    let tx = store.db.transaction().unwrap();
    assert!(results::invalidate_files(&tx, "b", &[file(4)]).unwrap());
    tx.commit().unwrap();
    a.at += 1;
    store.publish(&a);
    let writers: Vec<_> = (0..6).map(|i| writer(&store, i)).collect();
    assert_eq!(writers, ["b", "b", "b", "b", "a", "b"]);
}

/// 032-1268. The look for a walk or for the writer of a list reads the long rows.
#[test]
fn listings_without_a_change_read_no_list_and_no_walk() {
    let mut store = store();
    let mut trees = ["a", "b", "c"].map(|name| at_commit(name, 40, 15));
    // At the key of `a` another graph than that of `b`: only one is stored.
    for (tree, graph) in trees.iter_mut().zip(["x", "y"]) {
        let other = walks::view("w", "k", graph).files.remove(&walks::file());
        let row = tree.files.get_mut(&file(39)).unwrap();
        (row.key, row.walk) = (Some("one".into()), other.unwrap().walk);
    }
    for tree in &trees {
        store.publish(tree);
    }
    let listings = |store: &mut Store, trees: &mut [Inventory; 3]| {
        walks_read::READ.take();
        lists_read::READ.take();
        for tree in trees {
            tree.at += 1;
            prepare(store, tree);
            store.publish(tree);
        }
        (walks_read::READ.take(), lists_read::READ.take())
    };
    assert_eq!(listings(&mut store, &mut trees), (0, 0));
    assert_eq!(listings(&mut store, &mut trees), (0, 0));
    rekey(&mut trees[0], 7, "an edit");
    assert_eq!(listings(&mut store, &mut trees), (1, 0));
    let sql = "INSERT INTO meta VALUES ('x','y')";
    store.other.execute(sql, []).unwrap();
    assert!(
        listings(&mut store, &mut trees).0 > 0,
        "after a commit of another process"
    );
    assert_eq!(listings(&mut store, &mut trees).0, 0);
}

/// `context::quiet` and `hook_read::owner` say something only with the proof of
/// all files, and only where all lists fit their limits. Nothing is lost there.
#[test]
fn lists_that_a_hook_reads_whole_are_taken_at_each_listing() {
    let bytes = r#"["a","t0"]"#.len();
    let cases = [
        ((8 * bytes, 16), 8),
        ((8 * bytes - 1, 16), 0),
        ((8 * bytes, 15), 0),
    ];
    for (limits, taken) in cases {
        let (mut store, mut a, _) = pair(8);
        own::LIMITS.set(limits);
        a.at += 1;
        prepare(&mut store, &a);
        store.publish(&a);
        assert_eq!(trusted(&store, "a"), taken, "{limits:?}");
    }
}

#[test]
fn a_worktree_that_outgrows_the_hooks_and_shrinks_again() {
    let (mut store, mut small, mut b) = pair(8);
    let bytes = small.files.values().map(|row| row.paths.size().0).sum();
    own::LIMITS.set((bytes, 16));
    let mut list = |inv: &mut Inventory, at| {
        inv.at = at;
        prepare(&mut store, inv);
        store.publish(inv);
        (trusted(&store, "a"), trusted(&store, "b"))
    };
    assert_eq!(list(&mut small, 100), (8, 0));
    // One file more: that one is new, and the others are still its own.
    let mut large = at_commit("a", 9, 4);
    assert_eq!(list(&mut large, 101), (9, 0));
    assert_eq!(list(&mut b, 102), (1, 8), "b still fits");
    assert_eq!(list(&mut large, 103), (1, 8), "left to b");
    rekey(&mut large, 3, "edited");
    assert_eq!(list(&mut large, 104), (2, 7));
    // Work, and ten minutes since it last had all of them.
    large.revision += 1;
    assert_eq!(list(&mut large, 99 + 10 * MINUTE), (2, 7));
    assert_eq!(list(&mut large, 100 + 10 * MINUTE), (9, 0));
    assert_eq!(list(&mut b, 101 + 10 * MINUTE), (1, 8));
    // It fits again, with nothing new to say of the files that are left.
    assert_eq!(list(&mut small, 102 + 10 * MINUTE), (8, 0));
}

/// `status` tells by their lists which of the projects reads a source.
#[test]
fn a_file_of_several_projects_is_taken_at_each_listing() {
    let mut store = store();
    let web = TestFileRef::new("web", "t1");
    let mut trees = ["a", "b"].map(|name| {
        let (mut inv, mut more) = (at_commit(name, 4, 2), at_commit(name, 4, 2));
        let mut project = more.projects.remove("app").unwrap();
        project.hash = "env-web".into();
        project.descriptor = r#"{"project":"web","runnerName":"vitest"}"#.into();
        inv.projects.insert("web".into(), project);
        let row = more.files.remove(&file(1)).unwrap();
        inv.files.insert(web.clone(), row);
        inv
    });
    for tree in &trees {
        store.publish(tree);
    }
    for _ in 0..3 {
        for tree in &mut trees {
            tree.at += 1;
            prepare(&mut store, tree);
            store.publish(tree);
            let of = "SELECT count(*) FROM test_files WHERE path='t1' AND updated_by=";
            let of = format!("{of}'{}'", tree.worktree);
            assert_eq!(store.count(&of), 2, "both of {}", tree.worktree);
            assert_eq!(writer(&store, 0), "b", "of one project");
        }
    }
    // A part of the files does not tell that the other project has it too.
    let [a, _] = &mut trees;
    a.files.retain(|file, _| *file == web);
    (a.partial, a.at) = (true, a.at + 1);
    store.publish(a);
    let of = "SELECT updated_by FROM test_files WHERE project='web'";
    let by: String = store.db.query_row(of, [], |r| r.get(0)).unwrap();
    assert_eq!(by, "a");
}

#[test]
fn an_edit_takes_its_list_from_a_peer_at_once() {
    type Edit = fn(&mut File);
    let edits: [Edit; 3] = [
        |row| row.key = Some("edited".into()),
        |row| row.paths = r#"["new","t3"]"#.into(),
        |row| {
            row.walk = walks::view("a", "", "z")
                .files
                .remove(&walks::file())
                .unwrap()
                .walk
        },
    ];
    for edit in edits {
        let (mut store, mut a, _) = pair(8);
        store.publish(&a);
        assert_eq!(trusted(&store, "a"), 0, "nothing new");
        edit(a.files.get_mut(&file(3)).unwrap());
        (a.at, a.revision) = (a.at + 1, a.revision + 1);
        prepare(&mut store, &a);
        store.publish(&a);
        assert_eq!(writer(&store, 3), "a");
        assert_eq!((trusted(&store, "a"), trusted(&store, "b")), (1, 7));
        let text = "SELECT closure_paths FROM test_files WHERE path='t3'";
        let text: String = store.db.query_row(text, [], |r| r.get(0)).unwrap();
        assert_eq!(text, a.files[&file(3)].paths.text());
    }
}

#[test]
fn a_worktree_in_use_takes_all_lists_back_every_ten_minutes_at_most() {
    let (mut store, mut a, _) = pair(8);
    let start = a.at;
    // Nobody works there, however long it is.
    a.at = start + 60 * MINUTE;
    assert_eq!(changes(&mut store, &a)[0], 0);
    let works: [fn(&Store, &mut Inventory); 3] = [
        |store, a| hook(store, "a", a.at),
        |_, a| a.revision += 1,
        |store, a| {
            let sql = "INSERT OR REPLACE INTO meta VALUES ('head-move.a',?)";
            store.other.execute(sql, [a.at]).unwrap();
        },
    ];
    for work in works {
        let (mut store, mut a, mut b) = pair(8);
        a.at = start + 9 * MINUTE;
        work(&store, &mut a);
        assert_eq!(changes(&mut store, &a)[0], 0, "too early");
        a.at = start + 10 * MINUTE;
        prepare(&mut store, &a);
        store.publish(&a);
        assert_eq!(trusted(&store, "a"), 8);
        // The idle one leaves them. So does the other, without work since.
        b.at = a.at + 60 * MINUTE;
        assert_eq!(changes(&mut store, &b)[0], 0);
        hook(&store, "b", b.at);
        store.publish(&b);
        assert_eq!(trusted(&store, "b"), 8);
        a.at = b.at + 60 * MINUTE;
        assert_eq!(changes(&mut store, &a)[0], 0);
        // A clock set back does not hold it up for a day.
        hook(&store, "a", 5);
        a.at = 1;
        assert_eq!(changes(&mut store, &a)[0], 8);
    }
}

#[test]
fn a_peer_that_lost_the_key_of_its_list_loses_the_list() {
    for loss in [
        "UPDATE main.test_file_keys SET key='moved' WHERE worktree_id='b' AND path='t2'",
        "UPDATE main.test_file_keys SET key=NULL WHERE worktree_id='b' AND path='t2'",
        // The cleaner takes away a removed worktree.
        "DELETE FROM main.test_file_keys WHERE worktree_id='b' AND path='t2'",
    ] {
        let (mut store, mut a, _) = pair(5);
        a.at += 1;
        // Left alone here, and the peer moves before the last transaction.
        prepare(&mut store, &a);
        assert_eq!(writer(&store, 2), "b");
        store.other.execute(loss, []).unwrap();
        store.publish(&a);
        assert_eq!(writer(&store, 2), "a", "{loss}");
        assert_eq!(trusted(&store, "a"), 1, "{loss}");
    }
}

#[test]
fn a_list_that_is_not_bound_to_its_peer_is_repaired() {
    for damage in [
        "DELETE FROM test_file_list_walks WHERE path='t1'",
        "UPDATE test_file_list_walks SET key='other' WHERE path='t1'",
        "UPDATE test_file_list_walks SET list_updated_at=1 WHERE path='t1'",
        "UPDATE test_file_list_walks SET recorded_at=1 WHERE path='t1'",
        "UPDATE test_file_list_walks SET list_updated_by='c' WHERE path='t1'",
        "UPDATE test_files SET complete=1 WHERE path='t1'",
        "UPDATE test_files SET method='other' WHERE path='t1'",
        "DELETE FROM test_files WHERE path='t1'",
        "INSERT INTO test_file_list_package_views VALUES ('app','t1','[]','old')",
    ] {
        let (mut store, mut a, _) = pair(4);
        store.other.execute(damage, []).unwrap();
        a.at += 1;
        prepare(&mut store, &a);
        store.publish(&a);
        assert_eq!(writer(&store, 1), "a", "{damage}");
        assert_eq!(trusted(&store, "a"), 1, "{damage}");
    }
    // Its own row is repaired too, with nothing new to say.
    let (mut store, _, mut b) = pair(4);
    let damage = "UPDATE test_files SET closure_paths='[]' WHERE path='t1'";
    store.other.execute(damage, []).unwrap();
    b.at += 1;
    prepare(&mut store, &b);
    store.publish(&b);
    let left = "SELECT count(*) FROM test_files WHERE closure_paths='[]'";
    assert_eq!((store.count(left), trusted(&store, "b")), (0, 4));
}

/// It is left only as the very write that is remembered, and as long as its
/// writer is there with the same key, or with none if it had none.
#[test]
fn a_list_without_a_binding_is_taken_when_its_writer_moves_or_goes() {
    for damage in [
        "UPDATE main.test_file_keys SET key='moved' WHERE worktree_id='b' AND path='t1'",
        "UPDATE main.test_file_keys SET key=NULL WHERE worktree_id='b' AND path='t1'",
        "DELETE FROM main.test_file_keys WHERE worktree_id='b' AND path='t1'",
        "UPDATE test_files SET updated_at=1 WHERE path='t1'",
        "UPDATE test_files SET updated_by='c' WHERE path='t1'",
        "UPDATE test_files SET complete=1 WHERE path='t1'",
        "UPDATE test_files SET method='other' WHERE path='t1'",
        "DELETE FROM test_files WHERE path='t1'",
        "INSERT INTO test_file_list_package_views VALUES ('app','t1','[]','old')",
        "INSERT INTO test_file_list_walks SELECT project,'t1',key,walk_hash,list_updated_at,
             list_updated_by,recorded_at FROM test_file_list_walks WHERE path='t2'",
    ] {
        for has_key in [true, false] {
            let mut store = store();
            let mut trees = ["a", "b"].map(|name| at_commit(name, 4, 2));
            for tree in &mut trees {
                let row = tree.files.get_mut(&file(1)).unwrap();
                row.has_view = false;
                if !has_key {
                    (row.key, row.walk) = (None, None);
                }
                store.publish(tree);
            }
            let [a, _] = &mut trees;
            for _ in 0..2 {
                a.at += 1;
                assert_eq!(changes(&mut store, a)[0], 0, "left to b");
            }
            store.other.execute(damage, []).unwrap();
            a.at += 1;
            prepare(&mut store, a);
            store.publish(a);
            let same = !has_key && damage.contains("key=NULL");
            let by = if same { "b" } else { "a" };
            assert_eq!(writer(&store, 1), by, "{damage}, a key: {has_key}");
        }
    }
}

#[test]
fn a_lost_connection_forgets_only_what_was_not_committed() {
    let (mut store, mut a, _) = pair(6);
    store.publish(&a);
    // The store was busy: a new connection, and no list goes back.
    forget();
    a.at += 1;
    prepare(&mut store, &a);
    assert_eq!(changes(&mut store, &a)[0], 0);
    // An edit whose publication is rolled back is still owed.
    rekey(&mut a, 2, "edited");
    let tx = store.db.transaction().unwrap();
    a.replace_tracked(&tx).unwrap();
    tx.rollback().unwrap();
    forget();
    assert_eq!(writer(&store, 2), "b");
    assert_eq!(changes(&mut store, &a)[0], 1);
    assert_eq!(writer(&store, 2), "a");
}

#[test]
fn a_restart_and_a_new_worktree_at_an_old_path_take_their_lists_once() {
    let (mut store, mut a, mut b) = pair(6);
    // A new process, or stable in between: nothing is known.
    own::clear();
    forget();
    (a.at, b.at) = (a.at + 1, b.at + 1);
    assert_eq!(changes(&mut store, &a)[0], 6);
    assert_eq!(changes(&mut store, &b)[0], 6);
    for tree in [&a, &b, &a] {
        assert_eq!(changes(&mut store, tree)[0], 0);
    }
    own::gone("a");
    assert_eq!(changes(&mut store, &a)[0], 6);
}
