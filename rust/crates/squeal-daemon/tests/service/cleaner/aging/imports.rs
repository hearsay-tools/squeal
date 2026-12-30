//! The import rule, including the write that rechecks one read page.
use super::*;

/// Time just the production import walk, including the writer, commits and
/// courtesy pauses. From rust/ on both revisions with this test attached:
/// cargo test --locked --release -p squeal-daemon --features daemon-allocator --lib import_walk -- --ignored --nocapture
#[test]
#[ignore = "release timing on a quiet machine"]
fn import_walk() {
    for (n, shape) in [
        (0, "old"),
        (5, "old"),
        (64, "old"),
        (1000, "old"),
        (1000, "recent"),
        (1000, "groups"),
        (10000, "old"),
    ] {
        let f = Fixture::new();
        let db = open(&f, Main);
        db.execute_batch(
            "INSERT INTO worktrees(id,root,common_dir,is_main,registered_at)
            VALUES ('w','/none/w','/c',1,1)",
        )
        .unwrap();
        let at = if shape == "recent" { 200 } else { 100 };
        db.execute(
            "WITH RECURSIVE n(i) AS (SELECT 1 WHERE ?1>0 UNION ALL SELECT i+1 FROM n WHERE i<?1)
            INSERT INTO imports SELECT printf('p%05d',i),'','',?2 FROM n",
            (n, at),
        )
        .unwrap();
        if shape == "groups" {
            db.execute_batch(
                "INSERT INTO import_identities SELECT 'z'||id,id,1 FROM imports;
                INSERT INTO imports SELECT id,'','',100 FROM import_identities;
                INSERT INTO import_rekeys(worktree_id,import_id,project,path,list)
                    SELECT 'w',id,'p','a','' FROM import_identities WHERE id LIKE '%0';",
            )
            .unwrap();
        }
        let mut cleaner = Cleaner::new(&f.service);
        let start = Instant::now();
        cleaner.walk(&IMPORTS, 200, |_, _| Ok(())).unwrap();
        let elapsed = start.elapsed();
        let expected = match shape {
            "recent" => n,
            "groups" => 2 * (n / 10 + 5),
            _ => n.min(5),
        };
        assert_eq!(
            db.query_row("SELECT count(*) FROM imports", [], |r| r.get(0)),
            Ok(expected)
        );
        println!("{shape} {n} {} us", elapsed.as_micros());
    }
}

fn ids(db: &rusqlite::Connection) -> Vec<String> {
    db.prepare("SELECT id FROM imports ORDER BY id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_>>()
        .unwrap()
}

fn finish(tx: &Transaction<'_>, mut due: &[Key]) {
    while !due.is_empty() {
        let (done, _) = IMPORTS.take(tx, due, 4, ROWS).unwrap();
        assert!(done > 0);
        due = &due[done..];
    }
}

#[test]
fn a_parent_deletion_can_promote_a_later_identity_in_the_same_write() {
    let f = Fixture::new();
    let mut db = open(&f, Main);
    // Even the newest identity isn't ranked until its link goes. On a tie
    // 'f' beats 'g'. Deleting 'a' promotes 'z' before we reach its key.
    db.execute_batch(
        "INSERT INTO imports VALUES
        ('a','','',1),('b','','',2),('c','','',2),('d','','',2),('e','','',2),
        ('f','','',2),('g','','',2),('z','','',3),('zz','','',2);
        INSERT INTO import_identities VALUES ('z','a',1),('zz','a',2);",
    )
    .unwrap();
    let tx = db.transaction().unwrap();
    let [_, due] = IMPORTS.page(&tx, None, 4, PAGE).unwrap();
    assert_eq!(
        due,
        ["a", "g", "z", "zz"].map(|s| vec![Cell::Text(s.into())])
    );
    finish(&tx, &due);
    // 'f' was not on the read's due list. It goes on the next pass.
    assert_eq!(ids(&tx), ["b", "c", "d", "e", "f", "z"]);
    let [_, due] = IMPORTS.page(&tx, None, 4, PAGE).unwrap();
    assert_eq!(due, [vec![Cell::Text("f".into())]]);
}

#[test]
fn an_interrupted_import_rechecks_the_newest_five_and_live_references() {
    let f = Fixture::new();
    let mut db = open(&f, Main);
    db.execute_batch(
        "INSERT INTO imports VALUES
        ('a','','',1),('b','','',1),('c','','',1),('d','','',2),('e','','',2),
        ('f','','',2),('g','','',2),('h','','',2),('z','','',1);
        INSERT INTO import_identities VALUES ('z','c',1);
        WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<257)
        INSERT INTO import_files SELECT 'a','p',i,'','','','' FROM n;",
    )
    .unwrap();
    let tx = db.transaction().unwrap();
    let [_, due] = IMPORTS.page(&tx, None, 4, PAGE).unwrap();
    assert_eq!(due.len(), 4);
    assert_eq!(IMPORTS.take(&tx, &due, 4, ROWS).unwrap().0, 0);
    assert_eq!(
        tx.query_row("SELECT count(*) FROM import_files", [], |r| r.get(0)),
        Ok(1)
    );
    tx.commit().unwrap();
    open(&f, Main).execute_batch("DELETE FROM imports WHERE id='h';
        INSERT INTO meta VALUES ('importing:b','4');
        INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES ('w','/none/w','/c',1,1);
        INSERT INTO import_rekeys(worktree_id,import_id,project,path,list) VALUES ('w','z','p','a','');").unwrap();
    let tx = db.transaction().unwrap();
    finish(&tx, &due);
    assert_eq!(ids(&tx), ["a", "b", "c", "d", "e", "f", "g", "z"]);
    assert_eq!(
        tx.query_row("SELECT count(*) FROM import_files", [], |r| r.get(0)),
        Ok(1)
    );
}

#[path = "imports/replay.rs"]
mod replay;
