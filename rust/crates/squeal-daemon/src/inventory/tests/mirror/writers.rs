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
    assert_eq!(changes(&mut store, &b), [1, 1, 0, 0, 2]);
}

// The hook's list rule: own write, or the producer still holds our non-null key.
fn trusted(store: &Store, id: &str) -> i64 {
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

#[test]
fn an_older_binding_is_not_proof_after_an_external_write() {
    let mut store = Store::new();
    let (a, mut b) = (listing("a", 1), listing("b", 1));
    store.publish(&a);
    store
        .other
        .execute("UPDATE test_files SET updated_at=778", [])
        .unwrap();
    b.at = 779;
    store.publish(&b);
    assert_eq!(
        store.count(
            "SELECT count(*) FROM test_files JOIN test_file_list_walks USING(project,path)
        WHERE updated_by='b' AND list_updated_by='b' AND updated_at=779 AND list_updated_at=779"
        ),
        1
    );
}
