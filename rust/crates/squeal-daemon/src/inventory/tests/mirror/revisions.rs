use super::*;

#[test]
fn revision_refresh_keeps_the_marker_without_rewriting_the_key_index() {
    let mut store = Store::new();
    let mut inv = listing("a", 5);
    inv.files.get_mut(&file(0)).unwrap().key = None;
    store.publish(&inv);
    inv.revision += 1;
    store
        .other
        .execute_batch(
            "UPDATE test_file_keys SET pending='queued' WHERE path='t2';
         UPDATE test_file_keys SET key='peer' WHERE path='t3';
         DELETE FROM test_file_keys WHERE path='t4';",
        )
        .unwrap();
    store
        .db
        .execute_batch(
            "CREATE TEMP TABLE rewrites(path);
         CREATE TEMP TRIGGER audit AFTER UPDATE OF key,pending ON main.test_file_keys
         BEGIN INSERT INTO rewrites VALUES(NEW.path); END;",
        )
        .unwrap();
    let tx = store.db.transaction().unwrap();
    let mut dirty = vec![];
    let before = tx.total_changes();
    inv.membership(
        &tx,
        &inv.sorted(),
        &mut dirty,
        &mut Mirror::take(&tx).unwrap(),
    )
    .unwrap();
    assert_eq!(dirty, [file(0), file(2), file(3), file(4)]);
    let rewritten: String = tx
        .query_row("SELECT group_concat(path) FROM rewrites", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rewritten, "t2,t3");
    // Four updates with two marker writes each, one insert with one, two audit rows.
    assert_eq!(tx.total_changes() - before, 16);
    assert_eq!(
        walks::count(
            &tx,
            "SELECT count(*) FROM test_file_keys WHERE revision=43
        AND pending IS NULL AND (key='k'||substr(path,2) OR (path='t0' AND key IS NULL))"
        ),
        5
    );
}

#[test]
fn refresh_repairs_intervening_changes_in_order_and_rolls_back_on_error() {
    let mut store = Store::new();
    let mut inv = listing("a", 4);
    store.publish(&inv);
    inv.revision += 1;
    store
        .db
        .execute_batch(
            "CREATE TEMP TRIGGER disturb AFTER UPDATE ON main.test_file_keys WHEN NEW.path='t0'
         BEGIN DELETE FROM test_file_keys WHERE path='t1';
             UPDATE test_file_keys SET key='other',pending='queued' WHERE path='t2'; END;
         CREATE TEMP TRIGGER reject BEFORE UPDATE ON main.test_file_keys WHEN NEW.path='t3'
         BEGIN SELECT RAISE(ABORT,'last row'); END;",
        )
        .unwrap();
    let tx = store.db.transaction().unwrap();
    let err = inv.replace_tracked(&tx).unwrap_err();
    assert_eq!(err.to_string(), "last row");
    assert_eq!(
        walks::count(
            &tx,
            "SELECT count(*) FROM test_file_keys WHERE revision=43
        AND pending IS NULL AND key='k'||substr(path,2)"
        ),
        3
    );
    tx.rollback().unwrap();
    assert_eq!(
        store.count(
            "SELECT count(*) FROM test_file_keys WHERE revision=42
        AND pending IS NULL AND key='k'||substr(path,2)"
        ),
        4
    );
}

#[test]
fn a_same_writer_withdrawal_is_dirty_even_when_the_list_mirror_still_matches() {
    let mut store = Store::new();
    let mut inv = listing("a", 2);
    store.publish(&inv);
    let tx = store.db.transaction().unwrap();
    assert!(results::invalidate_files(&tx, "a", &[file(1)]).unwrap());
    tx.commit().unwrap();
    inv.revision += 1;
    let tx = store.db.transaction().unwrap();
    let mirror = Mirror::take(&tx).unwrap();
    assert!(mirror.files.contains_key(&file(1)));
    mirror.keep(&tx).unwrap();
    let (removed, dirty) = inv.replace_tracked(&tx).unwrap();
    assert!(removed.is_empty());
    assert_eq!(dirty, [file(1)]);
    assert_eq!(
        walks::count(
            &tx,
            "SELECT count(*) FROM test_file_keys WHERE revision=43
        AND pending IS NULL AND key='k'||substr(path,2)"
        ),
        2
    );
}
