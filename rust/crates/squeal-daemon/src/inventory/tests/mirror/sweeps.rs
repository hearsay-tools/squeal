//! 032-1150: the clock for unused walks is not a proof of stored data.
use super::*;

#[derive(Debug, Clone, Copy)]
enum Change {
    Edit,
    Environment,
    Foreign,
    Reopen,
    Withdrawal,
}

fn seed(store: &mut Store, a: &Inventory, peers: usize) {
    store.publish(a);
    let tx = store.db.transaction().unwrap();
    for i in 1..=peers {
        tx.execute(
            "INSERT INTO test_file_imports SELECT project,path,key||?1,environment,imports,1
            FROM test_file_imports WHERE key NOT LIKE '%/%'",
            [format!("/{i}")],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO test_file_keys SELECT ?1,project,path,key||?1,revision,pending
            FROM test_file_keys WHERE worktree_id='a'",
            [format!("/{i}")],
        )
        .unwrap();
    }
    tx.commit().unwrap();
    mirror::age();
}

fn edits(n: usize, peers: usize, change: Change, edits: usize) -> usize {
    let mut store = Store::new();
    let mut a = listing("a", n);
    seed(&mut store, &a, peers);
    let mut passes = 0;
    for i in 0..edits {
        rekey(&mut a, 7, &format!("edit{i}"));
        if i != 0 {
            match change {
                Change::Edit => (),
                Change::Environment => a.projects.get_mut("app").unwrap().hash = format!("env{i}"),
                Change::Foreign => {
                    store
                        .other
                        .execute(
                            "INSERT OR REPLACE INTO meta VALUES ('other',?1)",
                            [i.to_string()],
                        )
                        .unwrap();
                }
                Change::Reopen => forget(),
                Change::Withdrawal => {
                    store
                        .db
                        .execute(
                            "UPDATE test_file_keys SET key=NULL WHERE worktree_id='a'",
                            [],
                        )
                        .unwrap();
                }
            }
        }
        let tx = store.db.transaction().unwrap();
        a.replace_tracked(&tx).unwrap();
        LOOKED.take();
        a.sweep_all(&tx).unwrap();
        passes += usize::from(LOOKED.take().0 > 0);
        tx.commit().unwrap();
    }
    passes
}

#[test]
fn a_whole_pass_is_not_due_again_within_ten_minutes() {
    use Change::*;
    let counts =
        [Edit, Environment, Foreign, Reopen, Withdrawal].map(|change| edits(50, 9, change, 20));
    assert_eq!(counts, [1; 5]);
}

#[test]
fn a_withdrawal_does_not_visit_every_stored_walk_on_republication() {
    let mut store = Store::new();
    let mut a = listing("a", 50);
    seed(&mut store, &a, 9);
    store.publish(&a);
    LOOKED.take();
    let tx = store.db.transaction().unwrap();
    results::invalidate(&tx, "a", None).unwrap();
    tx.commit().unwrap();
    assert_eq!(store.count(WALKS), 500);
    rekey(&mut a, 7, "changed");
    store.publish(&a);
    assert_eq!(
        LOOKED.take(),
        (0, 1),
        "49 restored keys need no look at their walks"
    );
    assert_eq!(store.count(WALKS), 500);
}

#[test]
fn a_stable_peer_can_name_the_old_walk_after_a_sweep_is_queued() {
    for whole in [true, false] {
        let mut store = Store::new();
        let mut a = listing("a", 5);
        store.publish(&a);
        rekey(&mut a, 3, "new");
        if whole {
            mirror::age();
        }
        let tx = store.db.transaction().unwrap();
        a.replace_tracked(&tx).unwrap();
        let sweep = a.sweep(&tx).unwrap().unwrap();
        tx.commit().unwrap();
        store
            .other
            .execute(
                "INSERT INTO test_file_keys VALUES ('stable','app','t3','k3',1,NULL)",
                [],
            )
            .unwrap();
        let tx = store.db.transaction().unwrap();
        assert!(sweep.until(&tx, parts::far()).unwrap().is_none());
        tx.commit().unwrap();
        assert_eq!(store.count(WALKS), 6);
    }
}

#[test]
fn two_hundred_edits_leave_only_keys_lost_with_the_mirror() {
    let mut store = Store::new();
    let mut a = listing("a", 10);
    seed(&mut store, &a, 9);
    let mut passes = 0;
    for i in 0..200 {
        if i % 10 == 9 {
            forget();
        }
        let tx = store.db.transaction().unwrap();
        results::invalidate(&tx, "a", None).unwrap();
        rekey(&mut a, 7, &format!("edit{i}"));
        LOOKED.take();
        a.replace(&tx).unwrap();
        passes += usize::from(LOOKED.take().0 > 0);
        tx.commit().unwrap();
        assert_eq!(store.count(WALKS), 100 + (i + 1) / 10);
    }
    assert_eq!(passes, 1);
    let bytes = store.count("SELECT sum(length(imports)) FROM test_file_imports i WHERE NOT EXISTS
        (SELECT 1 FROM test_file_keys k WHERE k.key=i.key AND k.project=i.project AND k.path=i.path)");
    eprintln!("200 edits: {passes} whole pass, 20 unused walks ({bytes} bytes)");
    mirror::age();
    store.publish(&a);
    assert_eq!(store.count(WALKS), 100);
}

#[test]
fn a_whole_pass_abandoned_at_a_busy_store_is_due_next_time() {
    let mut store = Store::new();
    let mut a = listing("a", 5);
    store.publish(&a);
    mirror::age();
    rekey(&mut a, 3, "new");
    let tx = store.db.transaction().unwrap();
    a.replace_tracked(&tx).unwrap();
    let sweep = a.sweep(&tx).unwrap().unwrap();
    assert!(sweep.is_whole());
    tx.commit().unwrap();
    // As after the journal gives up on BEGIN IMMEDIATE and drops its job.
    drop(sweep);
    forget();
    store.publish(&a);
    assert_eq!(store.count(WALKS), 6);
    mirror::age();
    store.publish(&a);
    assert_eq!(store.count(WALKS), 5);
}
