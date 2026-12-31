//! 032-895: four meta rows hold a slot for each consumer of the worktree. A
//! guard compares the slot of its own consumer, not that of the others.
use super::*;

const ROWS: [&str; 4] = [
    "dev.consumer-generation:root",
    "registered-keys:root",
    "revision-registered:root",
    "view-mark:root",
];

fn value(tx: &Transaction<'_>, row: &str) -> Result<String> {
    tx.query_row("SELECT value FROM meta WHERE key=?", [row], |r| r.get(0))
}

fn put(tx: &Transaction<'_>, row: &str, value: &str) -> Result<()> {
    let changed = tx.execute("UPDATE meta SET value=? WHERE key=?", [value, row])?;
    assert_eq!(changed, 1, "{row}");
    Ok(())
}

#[test]
fn a_guard_ends_with_its_own_slot_and_not_with_that_of_another() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, |tx| {
        tx.execute_batch(
            "INSERT INTO revisions VALUES ('root',1,10,NULL,1,'watch','[]');
            INSERT INTO main.test_file_keys VALUES ('root','app','x','A',1,NULL);",
        )?;
        let first = register(tx, "first")?;
        tx.execute("UPDATE main.test_file_keys SET key='K'", [])?;
        let own = register(tx, "own")?;
        let read = test_news::read(tx, &own, 40, None)?;
        let same = |tx: &Transaction<'_>| read.guard().revalidate(tx);
        assert!(same(tx)?);
        let before = ROWS.map(|row| value(tx, row).unwrap());

        // Another start and an end. The end moves the own snapshot of the keys.
        register(tx, "late")?;
        assert!(same(tx)?);
        assert!(first.end(tx, 50)?);
        for (row, before) in ROWS.into_iter().zip(before) {
            assert_ne!(value(tx, row)?, before, "{row}");
        }
        assert!(same(tx)?);

        for row in ROWS {
            let kept = value(tx, row)?;
            // The own slot has gone, then the row cannot be read at all.
            for broken in ["{}", "[]", "{"] {
                put(tx, row, broken)?;
                assert!(!same(tx).unwrap_or(false), "{row} {broken}");
            }
            put(tx, row, &kept)?;
            assert!(same(tx)?, "{row}");
        }
        put(tx, ROWS[1], &value(tx, ROWS[1])?.replace("\"K\"", "\"L\""))?;
        assert!(!same(tx)?);
        Ok(())
    });
    writers.close().unwrap();
}
