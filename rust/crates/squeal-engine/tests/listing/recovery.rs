use super::*;
use squeal_watch::Loss;

#[test]
fn loss_with_no_hints_and_head_moves_recover_missed_edits() -> io::Result<()> {
    let repo = Repo::new();
    let mut e = repo.start(Ledger::default())?;
    e.start()?;
    assert_eq!(e.ledger.head().unwrap().head, None);
    repo.write("added", "new");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-qm", "first"]);
    let pass = e.stage(&hints(&["unrelated"]), 10)?;
    assert_eq!(pass.revision().changes().len(), 1);
    assert!(!pass.revision().head().dirty);
    assert!(pass.revision().head().head.is_some());
    e.apply(pass)?;
    fs::remove_file(repo.0.join("added"))?;
    repo.write("untracked", "yes");
    let pass = e.stage(
        &Batch {
            lost: Some(Loss::Dropped),
            ..hints(&[])
        },
        100,
    )?;
    assert_eq!(pass.revision().trigger(), Trigger::DroppedEvents);
    assert!(pass.revision().head().dirty);
    assert_eq!(pass.revision().changes().len(), 2);
    e.apply(pass)?;
    assert!(matches!(e.hash("untracked"), Content::Present(_)));
    assert_eq!(e.hash("added"), Content::Absent);
    let pass = e.stage(&full(), 200)?;
    assert!(pass.revision().changes().is_empty());
    e.apply(pass)?;
    Ok(())
}

#[test]
fn failed_observation_requests_full_retry_without_publishing_a_partial_pass() -> io::Result<()> {
    let repo = Repo::new();
    repo.write("d/file", "one");
    let mut e = repo.start(Ledger::default())?;
    e.listing.name(&mut e.ledger, "d/")?;
    e.start()?;
    let before = e.listing.view(&e.ledger, "d/");
    let epoch = e.ledger.epoch();
    repo.write("d/new", "x");
    repo.write(".git/index", "corrupt");
    assert!(e.stage(&hints(&["other"]), 10).is_err());
    assert_eq!(e.listing.view(&e.ledger, "d/"), before);
    assert_eq!(e.ledger.epoch(), epoch);
    fs::remove_file(repo.0.join(".git/index"))?;
    let retry = e.watch.drain(11).unwrap();
    assert!(retry.reconcile);
    let pass = e.stage(&retry, 11)?;
    assert_eq!(pass.revision().changes().len(), 1);
    assert_eq!(pass.moved(), ["d/"]);
    e.apply(pass)?;
    assert_ne!(e.listing.view(&e.ledger, "d/"), before);
    Ok(())
}

#[test]
fn stale_restart_rows_rechecked_and_out_of_order_ack_rejected() -> io::Result<()> {
    let repo = Repo::new();
    repo.write("d/a", "a");
    let mut first = repo.start(Ledger::default())?;
    first.start()?;
    let id = first.ledger.paths().lookup(b"d/a").unwrap();
    let row = first.ledger.record(id).unwrap().clone();
    drop(first);
    fs::remove_file(repo.0.join("d/a"))?;
    repo.write("d/b", "b");
    let restored = Ledger::restore(7, [(b"d/a", row)])?;
    let mut e = repo.start(restored)?;
    e.listing.name(&mut e.ledger, "d/")?;
    assert_eq!(e.hash("d/a"), Content::Unknown);
    let stale = e.stage(&full(), 0)?;
    assert_eq!(stale.revision().changes().len(), 2);
    repo.write("d/c", "c");
    let latest = e.stage(&full(), 10)?;
    e.apply(latest)?;
    let fresh = e.listing.view(&e.ledger, "d/");
    assert!(e.apply(stale).is_err());
    assert_eq!(e.ledger.number(), 8);
    assert_eq!(e.listing.view(&e.ledger, "d/"), fresh);
    assert_eq!(e.hash("d/a"), Content::Absent);
    assert!(matches!(e.hash("d/c"), Content::Present(_)));
    Ok(())
}

#[test]
fn a_removed_exact_input_keeps_its_ignore_class_even_without_a_directory_rule() -> io::Result<()> {
    let repo = Repo::new();
    let name = ":(literal)file.out";
    repo.write(".gitignore", "*.out\n");
    repo.write(name, "ignored");
    let mut e = repo.start(Ledger::default())?;
    let extra = e.ledger.intern(name.as_bytes())?;
    e.listing.set_extras(&[extra]);
    e.start()?;
    fs::remove_file(repo.0.join(name))?;
    let pass = e.stage(&hints(&[name]), 20)?;
    assert!(pass.revision().changes()[0].ignored);
    e.apply(pass)?;
    assert_eq!(e.hash(name), Content::Absent);
    Ok(())
}

#[test]
fn no_partial_observation_after_git_reports_an_unreadable_ignore_file() -> io::Result<()> {
    let repo = Repo::new();
    repo.write(".gitignore", "*.out\n");
    repo.write("result.out", "ignored");
    let mut e = repo.start(Ledger::default())?;
    e.start()?;
    fs::remove_file(repo.0.join(".gitignore"))?;
    std::os::unix::fs::symlink("missing", repo.0.join(".gitignore"))?;
    assert!(e.stage(&full(), 10).is_err());
    assert_eq!(e.hash("result.out"), Content::Unknown);
    Ok(())
}
