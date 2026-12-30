use super::*;

#[test]
fn the_upgrade_reads_the_run_index_not_every_old_result() {
    let db = database();
    let sql = format!("EXPLAIN QUERY PLAN {}", crate::results::upgrade::RESET);
    let plan = db
        .prepare(&sql)
        .unwrap()
        .query_map([], |r| r.get::<_, String>(3))
        .unwrap()
        .collect::<Result<Vec<_>>>()
        .unwrap();
    eprintln!("plan: {plan:?}");
    assert!(
        plan.iter()
            .any(|s| s.contains("COVERING INDEX results_by_run"))
    );
}

#[test]
fn the_upgrade_removes_exactly_the_same_rows_even_without_the_index() {
    const OLD: &str = "DELETE FROM results WHERE substr(run_id,33,1)='-'
        AND length(run_id)>33 AND substr(run_id,1,32) NOT GLOB '*[^a-f0-9]*'
        AND substr(run_id,34) NOT GLOB '*[^0-9]*'
        AND check_id IN (SELECT id FROM checks WHERE kind IN ('file','test'))";
    fn deleted(sql: &str, indexed: bool) -> Vec<i64> {
        let db = Connection::open_in_memory().unwrap();
        // Looser than D5: even allow NULLs. A missing run row cannot save an old pass.
        db.execute_batch(
            "CREATE TABLE checks(id INTEGER PRIMARY KEY, kind TEXT);
            INSERT INTO checks VALUES(1,'file'),(2,'test'),(3,'lint'),(4,'unknown'),(5,NULL);
            CREATE TABLE results(check_id INTEGER, run_id TEXT);
            CREATE INDEX results_by_check_time ON results(check_id);
            WITH ids(id) AS (VALUES(1),(2),(3),(4),(5),(6),(NULL)),
            runs(run) AS (VALUES(NULL),(''),('unknown'),('01234567-89ab-4cde-8567-89abcdef0123'),
                ('0123456789abcdef0123456789abcdef-1'),('0123456789abcdef0123456789abcdef-012'),
                ('0123456789abcdef0123456789abcdef-'),('0123456789abcdef0123456789abcdef-1x'),
                ('z123456789abcdef0123456789abcdef-1'))
            INSERT INTO results SELECT id,run FROM ids CROSS JOIN runs;",
        )
        .unwrap();
        if indexed {
            db.execute_batch("CREATE INDEX results_by_run ON results(run_id)")
                .unwrap();
        }
        let mut rows = db
            .prepare(&format!("{sql} RETURNING rowid"))
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<Vec<i64>>>()
            .unwrap();
        rows.sort_unstable();
        rows
    }
    let old = deleted(OLD, true);
    assert_eq!(old.len(), 4);
    for indexed in [true, false] {
        assert_eq!(deleted(crate::results::upgrade::RESET, indexed), old);
    }
}
