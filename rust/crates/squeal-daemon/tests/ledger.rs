use rusqlite::{Connection, Result};
use squeal_daemon::ledger::{Inventory, Revision, apply, load, register, replace_exact};
use squeal_engine::assembly::ExactInputs;
use squeal_engine::revision::{Batch, Candidate, Disk, HeadState, Ledger, Trigger};
use squeal_keys::files::ObjectFormat;

fn database() -> Result<Connection> {
    let db = Connection::open_in_memory()?;
    let schema = include_str!("../../../../test/contracts/store/schema.sql");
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
