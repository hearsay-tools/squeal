use super::*;

// Include WITHOUT ROWID tables, which SQLite's update hook omits.
pub(super) fn changes(store: &mut Store, inv: &Inventory) -> [i64; 5] {
    let tables = [
        "test_files",
        "test_file_list_walks",
        "test_file_imports",
        "test_file_keys",
        "meta",
    ];
    store
        .db
        .execute_batch("CREATE TEMP TABLE IF NOT EXISTS writes(name); DELETE FROM writes;")
        .unwrap();
    for table in tables {
        for op in ["INSERT", "UPDATE", "DELETE"] {
            let trigger = format!(
                "CREATE TEMP TRIGGER IF NOT EXISTS writes_{table}_{op} AFTER {op} ON main.{table}
                 BEGIN INSERT INTO writes VALUES ('{table}'); END"
            );
            store.db.execute_batch(&trigger).unwrap();
        }
    }
    store.publish(inv);
    tables.map(|table| store.count(&format!("SELECT count(*) FROM writes WHERE name='{table}'")))
}

#[test]
fn alternating_writers_change_only_one_file() {
    let mut store = Store::new();
    let (mut a, mut b) = (listing("a", 50), listing("b", 50));
    store.publish(&a);
    store.publish(&b);
    rekey(&mut a, 7, "new");
    // One claim, binding, new walk, key and two markers each for claim and key.
    assert_eq!(changes(&mut store, &a), [1, 1, 1, 1, 4]);
    b.at += 2;
    assert_eq!(changes(&mut store, &b), [0; 5], "nothing new to say");
}

// The hook's list rule: own write, or the producer still holds our non-null key.
pub(super) fn trusted(store: &Store, id: &str) -> i64 {
    store.count(&format!("SELECT count(*) FROM test_file_keys k JOIN test_files t USING(project,path)
        LEFT JOIN test_file_keys p ON p.worktree_id=t.updated_by AND p.project=t.project AND p.path=t.path
        WHERE k.worktree_id='{id}' AND k.key IS NOT NULL AND (t.updated_by='{id}' OR p.key=k.key)"))
}

#[test]
fn a_peer_repairs_only_lists_whose_producer_lost_its_key() {
    for loss in [
        "DELETE FROM test_file_keys WHERE worktree_id='a' AND path='t2'",
        "UPDATE test_file_keys SET key='branch' WHERE worktree_id='a' AND path='t2'",
        "UPDATE test_file_keys SET key=NULL WHERE worktree_id='a' AND path='t2'",
    ] {
        let mut store = Store::new();
        let (a, mut b, mut c) = (listing("a", 5), listing("b", 5), listing("c", 5));
        store.publish(&a);
        store.publish(&b);
        store.publish(&c);
        store.publish(&a); // A also owns the lists under last-publisher-wins.
        assert_eq!(
            store.count("SELECT count(*) FROM test_files WHERE updated_by='a'"),
            5
        );
        store.db.execute(loss, []).unwrap();
        for id in ["b", "c"] {
            assert_eq!(trusted(&store, id), 4, "{loss}");
        }
        let peers = "SELECT count(*) FROM test_file_keys WHERE worktree_id IN ('b','c')
            AND key IS NOT NULL AND pending IS NULL";
        assert_eq!(store.count(peers), 10);
        b.at += 1;
        assert_eq!(changes(&mut store, &b), [1, 1, 0, 0, 2], "{loss}");
        assert_eq!(trusted(&store, "c"), 5);
        c.at += 2;
        assert_eq!(changes(&mut store, &c), [0; 5]);
        let exact = "SELECT count(*) FROM test_files JOIN test_file_list_walks USING(project,path)
            WHERE updated_by=list_updated_by AND updated_at=list_updated_at AND recorded_at=updated_at
            AND ((path='t2' AND updated_by='b' AND updated_at=778) OR (path<>'t2' AND updated_by='a' AND updated_at=777))";
        assert_eq!(store.count(exact), 5);
    }
}

pub(super) fn prepare(store: &mut Store, inv: &Inventory) {
    let tx = store.db.transaction().unwrap();
    inv.prepare(&tx, 0, parts::far()).unwrap();
    tx.commit().unwrap();
}

#[test]
fn a_foreign_commit_costs_a_read_of_the_own_lists_not_a_rewrite() {
    let mut store = Store::new();
    let (mut a, mut b) = (listing("a", 8), listing("b", 8));
    store.publish(&a);
    store.publish(&b);
    // B leaves the lists to a, and needs no text to see that it can.
    for (inv, texts) in [(&mut a, 8), (&mut b, 0)] {
        store
            .other
            .execute("INSERT OR REPLACE INTO meta VALUES('foreign',?)", [texts])
            .unwrap();
        inv.at += 1;
        TEXTS.take();
        let before = store.db.total_changes();
        prepare(&mut store, inv);
        store.publish(inv);
        assert_eq!(TEXTS.take(), texts as usize);
        assert_eq!(store.db.total_changes() - before, 0);
    }
}

#[test]
fn only_the_exact_bound_write_survives_a_cold_read() {
    for damage in [
        "UPDATE test_files SET updated_at=778",
        "UPDATE test_files SET complete=1",
        "UPDATE test_files SET method='other'",
        "UPDATE test_files SET closure_paths='[]'",
        "UPDATE test_file_list_walks SET list_updated_at=1",
        "UPDATE test_file_list_walks SET list_updated_by='other'",
        "UPDATE test_file_list_walks SET recorded_at=0",
        "UPDATE test_file_list_walks SET key='other'",
        "UPDATE test_file_list_walks SET walk_hash='other'",
        "DELETE FROM test_file_list_walks",
        "INSERT INTO test_file_list_package_views VALUES ('app','t0','[]','old')",
        "INSERT INTO test_file_own_walks VALUES ('a','app','t0','k0','old',777)",
    ] {
        let mut store = Store::new();
        let (a, mut b) = (listing("a", 1), listing("b", 1));
        store.publish(&a);
        store.other.execute(damage, []).unwrap();
        b.at = 779;
        prepare(&mut store, &b);
        store.publish(&b);
        let repaired =
            "SELECT count(*) FROM test_files JOIN test_file_list_walks USING(project,path)
            WHERE updated_by='b' AND list_updated_by='b' AND updated_at=779 AND list_updated_at=779
            AND recorded_at=779 AND complete=0 AND key='k0'";
        assert_eq!(store.count(repaired), 1, "{damage}");
        assert_eq!(
            store.count("SELECT count(*) FROM test_file_list_package_views"),
            0
        );
    }
}

#[test]
fn a_key_lost_between_parts_ends_the_cold_proof() {
    let mut store = Store::new();
    let (a, b) = (listing("a", 1), listing("b", 1));
    store.publish(&a);
    forget();
    prepare(&mut store, &b);
    let tx = store.db.transaction().unwrap();
    results::invalidate(&tx, "a", None).unwrap();
    tx.commit().unwrap();
    store.publish(&b);
    assert_eq!(trusted(&store, "b"), 1);
}

#[test]
fn a_published_edit_keeps_its_hint_when_the_retained_writer_withdraws() {
    for loss in ["root", "project", "file", "delist", "failed", "tentative"] {
        let mut store = Store::new();
        let (mut a, mut b, c) = (listing("a", 5), listing("b", 5), listing("c", 5));
        for inv in [&a, &b, &c] {
            store.publish(inv);
        }
        b.revision += 1;
        b.at += 1;
        store.publish(&b);
        assert_eq!(
            store.count("SELECT count(*) FROM test_files WHERE updated_by='a'"),
            5
        );
        if loss == "tentative" {
            a.tentative = true;
            rekey(&mut a, 2, "new");
            store.publish(&a);
        } else if loss == "delist" {
            a.files.remove(&file(2));
            store.publish(&a);
        } else {
            let tx = store.db.transaction().unwrap();
            if loss == "failed" {
                withheld::Failed::all()
                    .apply(&tx, "a", a.revision + 1)
                    .unwrap();
            } else if loss == "file" {
                results::invalidate_files(&tx, "a", &[file(2)]).unwrap();
            } else {
                results::invalidate(&tx, "a", (loss == "project").then_some("app")).unwrap();
            }
            tx.commit().unwrap();
        }
        for id in ["b", "c"] {
            assert_eq!(trusted(&store, id), 5, "{loss}");
        }
        assert_eq!(store.count("SELECT count(*) FROM test_files JOIN test_file_list_walks USING(project,path)
            WHERE updated_by=list_updated_by AND updated_at=777 AND list_updated_at=777 AND recorded_at=777"),5);
        assert_eq!(changes(&mut store, &b), [0; 5]);
    }
}

#[test]
#[ignore = "032-1118: report cost of one large withdrawal with --nocapture"]
fn withdrawal_cost() {
    for n in [1, 9, 10] {
        let mut store = Store::new();
        store.publish(&listing("0", 2600));
        for i in 1..10 {
            store.db.execute("INSERT INTO test_file_keys SELECT ?,project,path,key,revision,pending FROM test_file_keys WHERE worktree_id='0'",[i.to_string()]).unwrap();
        }
        let started = Instant::now();
        let before = store.db.total_changes();
        let tx = store.db.transaction().unwrap();
        let mut batch = results::Invalidation::new(&tx).unwrap();
        for i in 0..n {
            assert!(batch.project(&i.to_string(), "app").unwrap());
        }
        batch.finish().unwrap();
        tx.commit().unwrap();
        eprintln!(
            "{n} x 2600: {:?}, {} changes",
            started.elapsed(),
            store.db.total_changes() - before
        );
    }
}

#[test]
fn a_withdrawal_cannot_repair_an_older_binding_or_transfer_to_a_different_key() {
    for damage in [
        "UPDATE test_file_list_walks SET list_updated_by='b'",
        "UPDATE test_file_list_walks SET list_updated_at=0",
        "UPDATE test_file_list_walks SET recorded_at=0",
        "UPDATE test_file_list_walks SET key='other'",
        "UPDATE test_file_keys SET key='other' WHERE worktree_id='b'",
        "UPDATE test_file_keys SET key=NULL WHERE worktree_id='b'",
        "UPDATE test_file_keys SET path='other' WHERE worktree_id='b'",
        "UPDATE test_file_keys SET project='other' WHERE worktree_id='b'",
    ] {
        let mut store = Store::new();
        for id in ["a", "b"] {
            store.publish(&listing(id, 1));
        }
        store.other.execute(damage, []).unwrap();
        let tx = store.db.transaction().unwrap();
        results::invalidate(&tx, "a", None).unwrap();
        tx.commit().unwrap();
        assert_eq!(
            store.count("SELECT count(*) FROM test_files WHERE updated_by='a'"),
            1,
            "{damage}"
        );
    }
}

#[test]
fn one_growth_chooses_only_a_surviving_owner() {
    for survivors in [0, 1] {
        let mut store = Store::new();
        for id in ["a", "b", "c"] {
            store.publish(&listing(id, 2));
        }
        let tx = store.db.transaction().unwrap();
        let before = tx.total_changes();
        let mut batch = results::Invalidation::new(&tx).unwrap();
        for id in ["a", "b", "c"].into_iter().take(3 - survivors) {
            assert!(batch.project(id, "app").unwrap());
        }
        batch.finish().unwrap();
        let changed = tx.total_changes() - before;
        tx.commit().unwrap();
        assert_eq!(changed, if survivors == 0 { 18 } else { 20 });
        assert_eq!(
            store.count("SELECT count(*) FROM test_files WHERE updated_by='c'"),
            2 * survivors as i64
        );
    }
}
