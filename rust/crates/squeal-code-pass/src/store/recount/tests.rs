use super::*;
use rusqlite::{Connection, StatementStatus};

/// Until 032-1307. SQLite 3.55 reads every state of the worktree for each batch.
const BEFORE: &str = "DELETE FROM states WHERE worktree_id=?1 AND (check_id,measure) IN
    (SELECT check_id,measure FROM states WHERE worktree_id=?1 LIMIT ?2)";
const W: &str = "w recount";

/// The first `rows` states of ids with gaps, not written in their order. Beside
/// them a worktree on each side of the name with the same checks.
fn store(rows: usize) -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(include_str!("../schema.sql")).unwrap();
    db.execute(
        "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM n WHERE i+1<?1),
           s(i,id,measure) AS (SELECT i, i/3*7+i/300, CASE i%3 WHEN 0 THEN 'complexity' WHEN 1 THEN 'crap' ELSE 'uncovered' END FROM n)
         INSERT INTO states(worktree_id,check_id,measure,outcome,counted_at,blob,changed_at)
         SELECT w.column1,id,measure,CASE WHEN i%5 THEN 'pass' ELSE 'fail' END,1,'b',1
         FROM s, (VALUES ('w'),('w recount'),('w recount2')) w WHERE ?1>0 ORDER BY i*7919%1009",
        [rows as i64],
    )
    .unwrap();
    db
}

fn rows(db: &Connection) -> Vec<(String, i64, String)> {
    let mut q = db
        .prepare("SELECT worktree_id,check_id,measure FROM states ORDER BY 1,2,3")
        .unwrap();
    let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)));
    rows.unwrap().collect::<Result<_>>().unwrap()
}

fn read(db: &mut Connection) -> Recount {
    let tx = db.transaction().unwrap();
    Recount::read(&StoreTx::new(&tx), "w").unwrap()
}

fn clear(db: &mut Connection) {
    let recount = read(db);
    let tx = db.transaction().unwrap();
    recount.clear(&tx).unwrap();
    tx.commit().unwrap();
}

#[test]
fn each_batch_takes_the_rows_that_it_took_before() {
    for count in [0, 1, 2, 511, 512, 513, 1024, 1025, 3000] {
        let (mut new, old) = (store(count), store(count));
        let batches = read(&mut new).reset;
        assert_eq!(batches, count.div_ceil(CHUNK));
        for left in (0..batches).rev() {
            clear(&mut new);
            old.execute(BEFORE, params![W, CHUNK as i64]).unwrap();
            assert_eq!(rows(&new), rows(&old), "{count} rows, {left} batches left");
            // What a start after a stop here would read.
            assert_eq!(read(&mut new).reset, left);
        }
        let left = rows(&new);
        assert_eq!(left.len(), 2 * count, "the worktrees beside it");
        assert!(left.iter().all(|r| r.0 != W));
        clear(&mut new);
        assert_eq!(rows(&new), left, "nothing is left to clear");
    }
}

#[test]
fn a_batch_reads_its_own_rows_only() {
    let steps = |count| {
        let db = store(count);
        let mut batch = db.prepare(STATES).unwrap();
        assert_eq!(batch.execute(params![W, CHUNK as i64]).unwrap(), CHUNK);
        batch.get_status(StatementStatus::VmStep)
    };
    let (few, many) = (steps(2 * CHUNK), steps(40 * CHUNK));
    assert!(many <= few + few / 10, "{few} steps, then {many}");
}
