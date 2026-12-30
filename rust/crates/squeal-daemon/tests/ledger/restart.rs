use super::*;

fn seeded(db: &mut Connection, root: &str) -> Result<Root> {
    let mut root = Root::new(db, root)?;
    let a = root.ledger.intern(b"src").unwrap();
    let b = root.ledger.intern(b"ignored.lock").unwrap();
    let stage = root
        .ledger
        .stage(
            &mut File("h", 1.5),
            batch(vec![Candidate::seed(a), Candidate::absent(b).ignored(true)]),
        )
        .unwrap();
    root.pass(db, stage)?;
    root.publish(db, &[b"src", b"ignored.lock"])?;
    Ok(root)
}

#[test]
fn stat_only_commit_or_new_seed_before_inventory_is_not_an_absence_proof() -> Result<()> {
    let mut db = database()?;
    let mut root = seeded(&mut db, "/repo")?;
    let stale = root.inventory(&[b"ignored.lock"])?;
    let path = root.ledger.intern(b"src").unwrap();
    let stage = root
        .ledger
        .stage(&mut File("h", 1.75), batch(vec![Candidate::file(path)]))
        .unwrap();
    assert_eq!(stage.touched(), &[path]);
    root.pass(&mut db, stage)?;
    let snap = root.snapshot(&mut db)?;
    assert_eq!(snap.revision, 0);
    assert_eq!(snap.rows[0].1.stat.mtime_ms, 1.75);
    assert!(snap.exact.is_none());
    assert!(replace_exact(&db.transaction()?, &stale).is_err());
    let retry = root.inventory(&[b"ignored.lock"])?;
    let tx = db.transaction()?;
    replace_exact(&tx, &retry)?;
    tx.rollback()?;
    assert!(root.snapshot(&mut db)?.exact.is_none());
    let tx = db.transaction()?;
    root.cursor = replace_exact(&tx, &retry)?;
    tx.commit()?;
    assert_eq!(
        root.snapshot(&mut db)?.exact,
        Some(root.exact(&[b"ignored.lock"]))
    );
    let other = root.ledger.intern(b"new.lock").unwrap();
    let stage = root
        .ledger
        .stage(
            &mut File("new", 1.75),
            batch(vec![Candidate::seed(other).ignored(true)]),
        )
        .unwrap();
    root.pass(&mut db, stage)?;
    let snap = root.snapshot(&mut db)?;
    assert_eq!(snap.revision, 0);
    assert_eq!(snap.rows.len(), 2);
    assert!(snap.exact.is_none());
    Ok(())
}

#[test]
fn quiet_reconciliation_preserves_exact_but_head_only_change_invalidates_it() -> Result<()> {
    let mut db = database()?;
    let mut root = seeded(&mut db, "/repo")?;
    let before = root.snapshot(&mut db)?;
    let path = root.ledger.intern(b"src").unwrap();
    let stage = root
        .ledger
        .stage(&mut File("h", 1.5), batch(vec![Candidate::file(path)]))
        .unwrap();
    assert!(stage.updates().is_empty());
    root.pass(&mut db, stage)?;
    let tx = db.transaction()?;
    let id = register(&tx, "/repo", "/repo/.git", true, 999)?;
    tx.commit()?;
    let tx = db.transaction()?;
    let restart = load(&tx, &id)?;
    tx.commit()?;
    assert_eq!(restart.rows, before.rows);
    assert_eq!(restart.exact, Some(root.exact(&[b"src", b"ignored.lock"])));
    let mut moved = batch(vec![]);
    moved.head.head = Some("new".into());
    let stage = root.ledger.stage(&mut File("", 0.), moved).unwrap();
    root.pass(&mut db, stage)?;
    let after = root.snapshot(&mut db)?;
    assert!(Inventory::capture(&before.cursor, &root.ledger, root.exact(&[b"src"])).is_err());
    assert_eq!(after.rows, before.rows);
    assert_eq!(after.revision, 0);
    assert!(after.exact.is_none());
    Ok(())
}

#[test]
fn stale_membership_cannot_return_even_when_revision_and_all_rows_match() -> Result<()> {
    let mut db = database()?;
    let mut root = seeded(&mut db, "/repo")?;
    let old: String = db.query_row(
        "SELECT value FROM meta WHERE key GLOB 'dev.ledger.*.exact'",
        [],
        |r| r.get(0),
    )?;
    let stale = root.inventory(&[b"ignored.lock"])?;
    root.publish(&mut db, &[])?;
    assert_eq!(root.snapshot(&mut db)?.exact, Some(root.exact(&[])));
    assert!(replace_exact(&db.transaction()?, &stale).is_err());
    db.execute(
        "UPDATE meta SET value=? WHERE key GLOB 'dev.ledger.*.exact'",
        [old],
    )?;
    assert!(root.snapshot(&mut db)?.exact.is_none());
    root.publish(&mut db, &[b"src"])?;
    assert_eq!(root.snapshot(&mut db)?.exact, Some(root.exact(&[b"src"])));
    for sql in [
        "UPDATE meta SET value='bad' WHERE key GLOB '*.exact'",
        "DELETE FROM meta WHERE key GLOB '*.stamp'",
        "DELETE FROM meta",
    ] {
        let tx = db.transaction()?;
        tx.execute(sql, [])?;
        let snap = load(&tx, &root.id)?;
        assert_eq!(snap.rows.len(), 1);
        assert!(snap.exact.is_none());
        tx.rollback()?;
    }
    Ok(())
}

#[test]
fn two_roots_with_matching_names_and_ids_stay_separate() -> Result<()> {
    let mut db = database()?;
    let mut a = seeded(&mut db, "/repo")?;
    let b = seeded(&mut db, "/peer")?;
    let before = b.snapshot(&mut db)?;
    assert!(Inventory::capture(&a.cursor, &a.ledger, b.exact(&[b"src"])).is_err());
    let mut stale = a.exact(&[b"src"]);
    stale.revision = 1;
    assert!(Inventory::capture(&a.cursor, &a.ledger, stale).is_err());
    a.ledger.intern(b"unverified").unwrap();
    assert!(a.inventory(&[b"unverified"]).is_err());
    let path = a.ledger.intern(b"src").unwrap();
    let stage = a
        .ledger
        .stage(&mut File("h-new", 2.), batch(vec![Candidate::file(path)]))
        .unwrap();
    assert!(Revision::capture(&b.cursor, &a.id, &a.ledger, &stage).is_err());
    a.pass(&mut db, stage)?;
    assert_eq!(a.snapshot(&mut db)?.revision, 1);
    let after = b.snapshot(&mut db)?;
    assert_eq!(after.cursor, before.cursor);
    assert_eq!(after.rows, before.rows);
    assert_eq!(after.exact, before.exact);
    let tx = db.transaction()?;
    assert!(register(&tx, "/repo", "/other/.git", true, 999).is_err());
    Ok(())
}

#[test]
fn already_partial_table_cannot_be_blessed_by_inventory_commit() -> Result<()> {
    let mut db = database()?;
    let mut root = seeded(&mut db, "/repo")?;
    db.execute("DELETE FROM file_hashes WHERE path='src'", [])?;
    root.publish(&mut db, &[b"src"])?;
    let snap = root.snapshot(&mut db)?;
    assert!(snap.rows.is_empty() && snap.exact.is_none());
    Ok(())
}

#[test]
fn one_edit_invalidates_the_proof_without_rewriting_all_exact_names() -> Result<()> {
    let tmp = tempfile::tempdir().unwrap();
    let mut db = with_schema(Connection::open(tmp.path().join("ledger.db"))?)?;
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0")?;
    let mut root = seeded(&mut db, "/repo")?;
    let names: Vec<_> = (0..4096)
        .map(|n| format!("nested/project/{n}/an-ignored-input.lock"))
        .collect();
    let names: Vec<_> = names.iter().map(|name| name.as_bytes()).collect();
    let absent = names
        .iter()
        .map(|name| Candidate::absent(root.ledger.intern(name).unwrap()).ignored(true))
        .collect();
    let stage = root.ledger.stage(&mut File("", 0.), batch(absent)).unwrap();
    root.pass(&mut db, stage)?;
    root.publish(&mut db, &names)?;
    db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")?;

    let path = root.ledger.intern(b"src").unwrap();
    let edit = root
        .ledger
        .stage(&mut File("edited", 3.), batch(vec![Candidate::file(path)]))
        .unwrap();
    root.pass(&mut db, edit)?;
    assert!(root.snapshot(&mut db)?.exact.is_none());
    root.publish(&mut db, &names)?;
    assert_eq!(root.snapshot(&mut db)?.exact, Some(root.exact(&names)));
    // The hex names alone span over 70 pages. The new proof, revision,
    // file and stamp fit on a handful, including their indexes.
    let frames: i64 = db.query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |r| r.get(1))?;
    assert!((1..24).contains(&frames), "{frames} WAL frames");
    Ok(())
}

#[test]
fn a_crash_after_the_edit_cannot_resurrect_the_previous_exact_proof() -> Result<()> {
    const PATH: &str = "SQUEAL_TEST_LEDGER_CUT";
    let mut tmp = None;
    if !isolation::run_exact(std::time::Duration::from_secs(30), |cmd| {
        let dir = tempfile::tempdir().unwrap();
        cmd.env(PATH, dir.path().join("ledger.db"));
        tmp = Some(dir);
    }) {
        let mut db = with_schema(Connection::open(std::env::var_os(PATH).unwrap())?)?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0")?;
        let mut root = seeded(&mut db, "/repo")?;
        assert!(root.snapshot(&mut db)?.exact.is_some());
        let src = root.ledger.intern(b"src").unwrap();
        let edit = root
            .ledger
            .stage(&mut File("edited", 3.), batch(vec![Candidate::file(src)]))
            .unwrap();
        root.pass(&mut db, edit)?;
        // No inventory and no connection destructor to checkpoint the edit.
        std::process::exit(0);
    }
    let tmp = tmp.unwrap();
    let mut db = Connection::open(tmp.path().join("ledger.db"))?;
    let id: String = db.query_row("SELECT id FROM worktrees", [], |r| r.get(0))?;
    let snapshot = load(&db.transaction()?, &id)?;
    assert_eq!(snapshot.revision, 1);
    assert!(snapshot.exact.is_none());
    Ok(())
}

#[test]
#[ignore = "review process protocol"]
fn review_exact_cut_child() -> Result<()> {
    let path=std::env::var_os("PROBE_DB").unwrap();
    let mut db=with_schema(Connection::open(path)?)?;
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0")?;
    let mut root=seeded(&mut db,"/repo")?;
    let mode=std::env::var("PROBE_EXACT_MODE").unwrap();
    let cut=std::env::var("PROBE_EXACT_CUT").unwrap();
    let old=root.snapshot(&mut db)?;
    assert!(old.exact.is_some());
    let src=root.ledger.intern(b"src").unwrap();
    let mut change=batch(vec![]);
    if mode=="head" {change.head.head=Some("moved".into());}
    else {change.candidates=vec![Candidate::file(src)];}
    let stage=root.ledger.stage(&mut File(if mode=="edit" {"edited"}else{"h"},if mode=="edit" {3.}else{1.75}),change).unwrap();
    let pass=Revision::capture(&root.cursor,&root.id,&root.ledger,&stage)?;
    let pause=|| {use std::io::Write;println!("REVIEW_EXACT_READY mode={mode} cut={cut}");std::io::stdout().flush().unwrap();std::thread::sleep(std::time::Duration::from_secs(60));panic!("expected SIGKILL");};
    if cut=="before-apply" {pause();}
    let tx=db.transaction()?;
    let next=apply(&tx,&pass)?;
    if cut=="uncommitted" {pause();}
    tx.commit()?;root.cursor=next;root.ledger.accept(stage).unwrap();
    if cut=="after-commit" {pause();}
    assert!(root.snapshot(&mut db)?.exact.is_none());
    let restore=if mode=="head" {batch(vec![])}else{batch(vec![Candidate::file(src)])};
    let stage=root.ledger.stage(&mut File("h",1.5),restore).unwrap();
    root.pass(&mut db,stage)?;
    let after=root.snapshot(&mut db)?;
    if mode!="edit" {assert_eq!(after.rows,old.rows);assert_eq!(after.revision,old.revision);}
    assert!(after.exact.is_none());
    if cut=="roundtrip" {pause();}
    unreachable!()
}

#[test]
#[ignore = "review process protocol"]
fn review_exact_inspect() -> Result<()> {
    let mut db=Connection::open(std::env::var_os("PROBE_DB").unwrap())?;
    let id:String=db.query_row("SELECT id FROM worktrees",[],|r|r.get(0))?;
    let snap=load(&db.transaction()?,&id)?;
    let raw:i64=db.query_row("SELECT count(*) FROM meta WHERE key GLOB 'dev.ledger.*.exact'",[],|r|r.get(0))?;
    println!("REVIEW_EXACT_INSPECT revision={} exact={} raw={raw}",snap.revision,snap.exact.is_some());
    Ok(())
}
