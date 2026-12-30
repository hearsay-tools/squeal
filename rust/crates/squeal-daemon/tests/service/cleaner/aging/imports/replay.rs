//! Compare each bounded write to the original per-key rank, including writes
//! that return zero because they stopped partway through an import's files.
use super::*;

// 81a980abab, IMPORTS.due. Deliberately independent of the optimized query.
const ORIGINAL: &str = "WITH p(id) AS (SELECT coalesce((SELECT import_id FROM import_identities WHERE id=?3),?3)),
        g(id) AS (SELECT id FROM p UNION SELECT i.id FROM p JOIN import_identities i ON i.import_id=p.id)
        SELECT EXISTS (SELECT 1 FROM p JOIN imports i ON i.id=p.id AND i.imported_at<?1)
        AND (SELECT id FROM p) NOT IN (SELECT id FROM imports
            WHERE id NOT IN (SELECT id FROM import_identities) ORDER BY imported_at DESC,id LIMIT 5)
        AND NOT EXISTS (SELECT 1 FROM p JOIN meta m ON m.key='importing:'||p.id
            WHERE CAST(m.value AS INTEGER)>=?1)
        AND NOT EXISTS (SELECT 1 FROM g JOIN results r ON r.worktree_id='import:'||g.id)
        AND NOT EXISTS (SELECT 1 FROM g JOIN known_states k ON k.origin_worktree='import:'||g.id
            WHERE k.origin_worktree GLOB 'import:*' AND k.worktree_id IN (SELECT id FROM worktrees))
        AND NOT EXISTS (SELECT 1 FROM g CROSS JOIN worktrees w JOIN import_rekeys r
            ON r.worktree_id=w.id AND r.import_id=g.id)";

fn due(tx: &Transaction<'_>, key: &Key) -> bool {
    tx.query_row(ORIGINAL, (4, "[]", &key[0]), |r| r.get(0))
        .unwrap()
}

fn image(tx: &Transaction<'_>) -> Vec<Vec<String>> {
    [
        "imports",
        "import_identities",
        "import_files",
        "import_exported_files",
        "meta",
    ]
    .map(|table| {
        let sql = format!(
            "SELECT json_array({}) FROM {table} ORDER BY 1",
            match table {
                "imports" => "id,imported_at",
                "import_identities" => "id,import_id,slot",
                "meta" => "key,value",
                _ => "import_id,project,path",
            }
        );
        tx.prepare(&sql)
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_>>()
            .unwrap()
    })
    .into()
}

// Replay the committed prefix of a take, plus the first unfinished key if
// the write removed a chunk from it. Check the exact rows after every cut.
fn compare(tx: &Transaction<'_>, keys: &[Key], limit: usize) -> usize {
    tx.execute_batch("SAVEPOINT before_take").unwrap();
    let (done, _) = IMPORTS.take(tx, keys, 4, limit).unwrap();
    let actual = image(tx);
    tx.execute_batch("ROLLBACK TO before_take; RELEASE before_take")
        .unwrap();
    for key in &keys[..done] {
        if due(tx, key) {
            for sql in IMPORTS.delete {
                let n = tx.execute(sql, (4, "[]", &key[0])).unwrap();
                assert!(n == 0 || !sql.contains("LIMIT"));
            }
        }
    }
    if image(tx) != actual {
        let key = &keys[done];
        assert!(due(tx, key));
        for sql in &IMPORTS.delete[..2] {
            if tx.execute(sql, (4, "[]", &key[0])).unwrap() > 0 {
                break;
            }
        }
    }
    assert_eq!(image(tx), actual);
    done
}

#[test]
fn replay_pages_alias_changes_and_partial_writes_against_the_original_rank() {
    let f = Fixture::new();
    let mut db = open(&f, Main);
    for seed in 0..12 {
        let tx = db.transaction().unwrap();
        tx.execute(
            "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM n WHERE i<39)
            INSERT INTO imports SELECT printf('i%02d',i),'','',(i*13+?1)%5 FROM n",
            [seed as i64],
        )
        .unwrap();
        // Both directions, dangling edges, two aliases per parent, chains,
        // cycles and a self-link. IDs include bytes that need JSON escaping.
        tx.execute_batch(
            "INSERT INTO imports VALUES ('雪','','',2),('a'||char(0)||'b','','',3);
            INSERT INTO import_identities VALUES ('i00','i03',1),('i07','i03',2),
              ('i34','i01',1),('i38','i01',2),('i39','i34',1),('雪','i01',3),
              ('i12','i12',1),('i15','i18',1),('i18','i15',1),('i27','absent',1),
              ('missing','i10',1),('a'||char(0)||'b','i11',1);
            WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<257)
              INSERT INTO import_files SELECT 'i01','p',i,'','','','' FROM n;
            INSERT INTO import_exported_files SELECT * FROM import_files;",
        )
        .unwrap();
        let mut last = None;
        let mut changed = false;
        loop {
            let [mut keys, candidates] = IMPORTS
                .page(&tx, last.as_ref(), 4, [5, 17, PAGE][seed % 3])
                .unwrap();
            let expected: Vec<_> = keys.iter().filter(|key| due(&tx, key)).cloned().collect();
            assert_eq!(candidates, expected);
            last = keys.pop();
            if last.is_none() {
                break;
            }
            if !changed {
                tx.execute_batch(
                    "DELETE FROM imports WHERE id='i02';
                    UPDATE imports SET imported_at=3 WHERE id='i01';
                    INSERT INTO meta VALUES ('importing:i06','4');
                    INSERT INTO import_identities VALUES ('i04','i08',1);",
                )
                .unwrap();
                changed = true;
            }
            let mut left = candidates.as_slice();
            for _ in 0..64 {
                if left.is_empty() {
                    break;
                }
                let done = compare(&tx, left, [1, 7, ROWS][(seed / 3) % 3]);
                left = &left[done..];
            }
            assert!(left.is_empty());
        }
        tx.rollback().unwrap();
        assert!(ids(&db).is_empty());
    }
}

#[test]
fn unlink_discards_the_rank_and_a_rolled_back_write_leaves_no_state() {
    let f = Fixture::new();
    let mut db = open(&f, Main);
    // Fault injection: a link deletion changes rank outside the group too.
    // Only the original order over the live table can see that 'b' now stays.
    db.execute_batch(
        "INSERT INTO imports VALUES
        ('a','','',1),('b','','',1),('c','','',2),('d','','',2),('e','','',2),
        ('f','','',2),('g','','',2),('z','','',1);
        INSERT INTO import_identities VALUES ('z','a',1);
        CREATE TEMP TRIGGER rerank AFTER DELETE ON import_identities BEGIN
            UPDATE imports SET imported_at=3 WHERE id='b';
        END;",
    )
    .unwrap();
    let tx = db.transaction().unwrap();
    let [_, candidates] = IMPORTS.page(&tx, None, 4, PAGE).unwrap();
    finish(&tx, &candidates);
    assert_eq!(ids(&tx), ["b", "c", "d", "e", "f", "g"]);
    tx.rollback().unwrap();
    db.execute_batch(
        "DROP TRIGGER rerank;
        CREATE TEMP TRIGGER fail AFTER DELETE ON imports WHEN OLD.id='b' BEGIN
            SELECT RAISE(ABORT,'injected error after unlink');
        END;",
    )
    .unwrap();
    let tx = db.transaction().unwrap();
    let before = image(&tx);
    let mut left = candidates.as_slice();
    loop {
        match IMPORTS.take(&tx, left, 4, ROWS) {
            Ok((n, _)) => {
                assert!(n > 0 && n < left.len());
                left = &left[n..];
            }
            Err(e) => {
                assert!(e.to_string().contains("injected error after unlink"));
                break;
            }
        }
    }
    tx.rollback().unwrap();
    db.execute_batch("DROP TRIGGER fail").unwrap();
    let tx = db.transaction().unwrap();
    assert_eq!(image(&tx), before);
    finish(&tx, &candidates);
    assert_eq!(ids(&tx), ["c", "d", "e", "f", "g"]);
}
