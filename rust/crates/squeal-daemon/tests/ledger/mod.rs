use rusqlite::{Connection, Result};
use squeal_daemon::ledger::{Inventory, Revision, apply, load, register, replace_exact};
use squeal_engine::assembly::ExactInputs;
use squeal_engine::revision::{Batch, Candidate, Disk, HeadState, Ledger, Trigger};
use squeal_keys::files::ObjectFormat;

fn database() -> Result<Connection> {
    with_schema(Connection::open_in_memory()?)
}

fn with_schema(db: Connection) -> Result<Connection> {
    let schema = include_str!("../../../../../test/contracts/store/schema.sql");
    let main = schema.split_once("-- database: store.sqlite").unwrap().1;
    db.execute_batch(main.split_once("-- database: code.sqlite").unwrap().0)?;
    Ok(db)
}

fn batch(candidates: Vec<Candidate>) -> Batch {
    Batch {
        trigger: Trigger::Watch,
        created_at: 456,
        head: HeadState {
            head: Some("abc".into()),
            dirty: true,
            unmerged: Some(vec![]),
        },
        candidates,
    }
}

#[test]
fn partial_rows_cannot_prove_absence_even_at_the_same_revision() -> Result<()> {
    let mut db = database()?;
    let tx = db.transaction()?;
    let id = register(&tx, "/repo", "/repo/.git", true, 123)?;
    let base = load(&tx, &id)?;
    tx.commit()?;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    std::fs::write(root.join("tracked"), "current").unwrap();
    let mut disk = Disk::new(&root, ObjectFormat::Sha1, || 12345).unwrap();
    let mut ledger = Ledger::default();
    let absent = ledger.intern(b"ignored.lock").unwrap();
    let tracked = ledger.intern(b"tracked").unwrap();
    let stage = ledger
        .stage(
            &mut disk,
            batch(vec![Candidate::seed(tracked), Candidate::absent(absent)]),
        )
        .unwrap();
    let pass = Revision::capture(&base.cursor, &id, &ledger, &stage)?;
    let tx = db.transaction()?;
    let cursor = apply(&tx, &pass)?;
    tx.commit()?;
    ledger.accept(stage).unwrap();
    let inputs = ExactInputs {
        worktree: id.clone(),
        revision: 0,
        names: vec![b"ignored.lock".to_vec()],
    };
    let inv = Inventory::capture(&cursor, &ledger, inputs.clone())?;
    let tx = db.transaction()?;
    replace_exact(&tx, &inv)?;
    tx.commit()?;
    let tx = db.transaction()?;
    assert_eq!(load(&tx, &id)?.exact, Some(inputs));
    tx.execute("DELETE FROM file_hashes WHERE path='tracked'", [])?;
    assert!(load(&tx, &id)?.exact.is_none());
    tx.rollback()?;
    let tx = db.transaction()?;
    tx.execute("UPDATE file_hashes SET inode=inode+1", [])?;
    assert!(load(&tx, &id)?.exact.is_none());
    tx.rollback()?;
    let tx = db.transaction()?;
    tx.execute(
        "INSERT INTO file_hashes VALUES (?, 'extra', 1, 2, 3, 4, 'h')",
        [&id],
    )?;
    assert!(load(&tx, &id)?.exact.is_none());
    Ok(())
}

mod fixture;
use fixture::{File, Root};
#[path = "../common/isolation.rs"]
mod isolation;
mod kept;
mod restart;

#[test]
fn mixed_and_raw_only_changes_do_not_alias_literal_replacement_text() -> Result<()> {
    let mut db = database()?;
    let mut root = Root::new(&mut db, "/repo")?;
    let text = "�".as_bytes();
    let raw = b"\xff";
    let a = root.ledger.intern(text).unwrap();
    let b = root.ledger.intern(raw).unwrap();
    let stage = root
        .ledger
        .stage(
            &mut File("h-old", 1.5),
            batch(vec![Candidate::file(b), Candidate::file(a).ignored(true)]),
        )
        .unwrap();
    root.pass(&mut db, stage)?;
    root.publish(&mut db, &[raw, text])?;
    let snap = root.snapshot(&mut db)?;
    assert_eq!(snap.revision, 1);
    assert_eq!(snap.exact, Some(root.exact(&[raw, text])));
    assert_eq!(
        snap.rows,
        vec![
            (text.to_vec(), root.ledger.record(a).unwrap().clone()),
            (raw.to_vec(), root.ledger.record(b).unwrap().clone())
        ]
    );
    let visible: String = db.query_row(
        "SELECT changes FROM revisions WHERE number=1 AND created_at=456
         AND dirty=1 AND trigger='watch' AND head='abc'",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(
        visible,
        r#"[{"path":"�","oldHash":null,"newHash":"h-old","ignored":true}]"#
    );
    let tx = db.transaction()?;
    assert_eq!(
        tx.execute("DELETE FROM meta WHERE key GLOB 'dev.ledger.*.raw.*'", [])?,
        1
    );
    assert!(load(&tx, &root.id)?.exact.is_none());
    tx.rollback()?;

    let mut edit = batch(vec![Candidate::file(b).ignored(true)]);
    edit.trigger = Trigger::DroppedEvents;
    edit.head.head = None;
    let stage = root.ledger.stage(&mut File("h-new", 1.75), edit).unwrap();
    root.pass(&mut db, stage)?;
    let snap = root.snapshot(&mut db)?;
    assert_eq!(snap.revision, 2);
    assert!(snap.exact.is_none());
    assert_eq!(snap.rows[0].1.hash.as_ref(), "h-old");
    assert_eq!(snap.rows[1].1.hash.as_ref(), "h-new");
    let visible: String = db.query_row(
        "SELECT changes FROM revisions WHERE number=2 AND head IS NULL
         AND trigger='dropped-events'",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(visible, "[]");
    let hidden: String = db.query_row(
        "SELECT value FROM meta WHERE key GLOB 'dev.ledger.*.changes.2'",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(
        hidden,
        r#"[{"pathHex":"ff","oldHash":"h-old","newHash":"h-new","ignored":true}]"#
    );
    let stage = root
        .ledger
        .stage(&mut File("", 0.), batch(vec![Candidate::absent(b)]))
        .unwrap();
    root.pass(&mut db, stage)?;
    root.publish(&mut db, &[raw])?;
    let snap = root.snapshot(&mut db)?;
    assert_eq!(snap.rows.len(), 1);
    assert_eq!(snap.rows[0].0, text);
    assert_eq!(snap.exact, Some(root.exact(&[raw])));
    Ok(())
}

#[test]
fn failed_append_rolls_back_removal_and_invalidation_before_exact_retry() -> Result<()> {
    let mut db = database()?;
    let mut root = Root::new(&mut db, "/repo")?;
    let path = root.ledger.intern(b"src/ledger.ts").unwrap();
    let stage = root
        .ledger
        .stage(&mut File("h-old", 1.5), batch(vec![Candidate::seed(path)]))
        .unwrap();
    root.pass(&mut db, stage)?;
    root.publish(&mut db, &[b"src/ledger.ts"])?;
    let before = root.snapshot(&mut db)?;
    let stage = root
        .ledger
        .stage(&mut File("", 0.), batch(vec![Candidate::absent(path)]))
        .unwrap();
    let pass = Revision::capture(&root.cursor, &root.id, &root.ledger, &stage)?;
    let tx = db.transaction()?;
    tx.execute_batch(
        "CREATE TEMP TRIGGER fault BEFORE INSERT ON revisions
         BEGIN SELECT RAISE(ABORT,'fault'); END;",
    )?;
    assert!(apply(&tx, &pass).unwrap_err().to_string().contains("fault"));
    tx.rollback()?;
    let restored = root.snapshot(&mut db)?;
    assert_eq!(restored.cursor, before.cursor);
    assert_eq!(restored.rows, before.rows);
    assert_eq!(restored.exact, before.exact);
    let tx = db.transaction()?;
    apply(&tx, &pass)?;
    tx.commit()?;
    let snap = root.snapshot(&mut db)?;
    assert_eq!(snap.revision, 1);
    assert!(snap.rows.is_empty() && snap.exact.is_none());
    assert!(apply(&db.transaction()?, &pass).is_err());
    let changes: String = db.query_row("SELECT changes FROM revisions", [], |r| r.get(0))?;
    assert_eq!(
        changes,
        r#"[{"path":"src/ledger.ts","oldHash":"h-old","newHash":null}]"#
    );
    Ok(())
}

mod engine;
