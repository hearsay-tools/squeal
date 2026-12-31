use super::*;

#[test]
fn inventory_rechecks_every_witness_input_but_does_not_hash_unchanged_files_again() {
    let mut db = database();
    let (inv, _) = fixture(3);
    publish(&mut db, &inv, None, false);
    seed_history(&mut db, &inv);
    publish(&mut db, &inv, None, false);
    let replay = || crate::inventory::witness::REHASHES.take();
    replay();
    db.execute("UPDATE main.known_states SET validity='stale'", [])
        .unwrap();
    publish(&mut db, &inv, None, false);
    assert_eq!(replay(), 0);
    for sql in [
        "UPDATE main.known_states SET duration_ms=15.1 WHERE check_id=2",
        "UPDATE main.known_states SET summary='' WHERE check_id=2",
        "UPDATE checks SET full_name='other' WHERE id=2",
        "DELETE FROM main.known_states WHERE check_id=2",
        "UPDATE runs SET log_dir='other'",
        "UPDATE meta SET value=replace(value,'peer','other') WHERE key LIKE 'dev.results.%'",
    ] {
        let tx = db.transaction().unwrap();
        assert!(tx.execute(sql, []).unwrap() > 0);
        results::reclassify(&tx, ROOT, &[]).unwrap();
        let n: i64 = tx
            .query_row(
                "SELECT count(*) FROM known_states WHERE validity='current'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            n,
            if sql.contains("runs") || sql.contains("meta") {
                0
            } else {
                14
            },
            "{sql}"
        );
        tx.rollback().unwrap();
        publish(&mut db, &inv, None, false);
        assert_eq!(
            results::load(&db.transaction().unwrap(), ROOT)
                .unwrap()
                .len(),
            3
        );
    }
}

#[test]
fn keeping_the_list_neither_borrows_a_result_nor_prevents_withdrawal() {
    use super::super::mirror::{Store, file, listing};
    let mut store = Store::new();
    let (a, mut b) = (listing("a", 2), listing(ROOT, 2));
    store.publish(&a);
    store.publish(&b);
    seed_history(&mut store.db, &b);
    let current = "SELECT count(*) FROM known_states WHERE validity='current'";
    assert_eq!(store.count(current), 14);
    let tx = store.db.transaction().unwrap();
    results::invalidate_files(&tx, ROOT, &[file(0)]).unwrap();
    tx.commit().unwrap();
    store.publish(&a);
    assert_eq!(store.count(current), 7, "a peer cannot restore our claims");
    b.files.get_mut(&file(0)).unwrap().key = Some("different".into());
    store.publish(&b);
    assert_eq!(
        store.count(current),
        7,
        "a new key cannot use the old result"
    );
    b.files.get_mut(&file(0)).unwrap().key = Some("k0".into());
    store.publish(&b);
    assert_eq!(store.count(current), 14, "our witnessed key is back");
}
