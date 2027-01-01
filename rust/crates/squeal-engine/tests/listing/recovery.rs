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
    assert!(e.listing.below(&e.ledger, "d").is_err());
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

#[test]
fn a_foreign_listing_cannot_publish_another_worktrees_observation() -> io::Result<()> {
    let one = Repo::new();
    let two = Repo::new_named("other");
    one.write("d/file", "one");
    let mut first = one.start(Ledger::default())?;
    first.listing.name(&mut first.ledger, "d/")?;
    let mut other = two.start(Ledger::default())?;
    let pass = first.stage(&full(), 0)?;
    assert!(other.listing.accept(&mut first.ledger, pass).is_err());
    assert_eq!(first.ledger.epoch(), 0);
    assert_eq!(other.listing.hash(&other.ledger, "d/"), None);
    Ok(())
}

#[test]
fn conflicts_have_one_raw_id_and_clear_only_on_a_successful_pass() -> io::Result<()> {
    let repo = Repo::new();
    let name = "a space\nand newline";
    repo.write(name, "base");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-qm", "base"]);
    repo.git(&["checkout", "-qb", "other"]);
    repo.write(name, "theirs");
    repo.git(&["commit", "-qam", "change"]);
    repo.git(&["checkout", "-qb", "ours", "HEAD^"]);
    repo.write(name, "ours");
    repo.git(&["commit", "-qam", "ours"]);
    assert_eq!(repo.run(&["merge", "other"]).status.code(), Some(1));
    let mut e = repo.start(Ledger::default())?;
    e.start()?;
    let id = e.ledger.paths().lookup(name.as_bytes()).unwrap();
    assert_eq!(e.ledger.head().unwrap().unmerged, Some(vec![id]));
    repo.git(&["add", "."]);
    let pass = e.stage(&full(), 5)?;
    assert_eq!(pass.revision().head().unmerged, Some(vec![]));
    assert_eq!(e.ledger.head().unwrap().unmerged, Some(vec![id]));
    e.apply(pass)?;
    assert_eq!(e.ledger.head().unwrap().unmerged, Some(vec![]));
    Ok(())
}

#[test]
fn a_large_missing_input_set_costs_one_ignore_call_and_no_path_argv() -> io::Result<()> {
    let repo = Repo::new();
    let trace = repo.0.join(".git/calls");
    let env = WorktreeEnv::new(
        repo.0.clone(),
        repo.0.clone(),
        repo.0.clone(),
        "/usr/bin/git".into(),
        None,
        [
            ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
            ("GIT_TRACE".into(), trace.clone().into()),
        ]
        .into(),
    )?;
    let mut ledger = Ledger::default();
    let extras = (0..1000)
        .map(|i| ledger.intern(format!("excluded-user-data-{i}").as_bytes()))
        .collect::<io::Result<Vec<_>>>()?;
    let mut listing = Listing::new(&env, Duration::from_secs(5))?;
    listing.set_extras(&extras);
    let mut watch = Watch::start(&repo.0, listing.watch_spec(&ledger)?, 0)?;
    fs::write(&trace, "")?;
    let pass = listing.stage(&mut ledger, &mut watch, &full(), 0, 1234)?;
    assert_eq!(pass.revision().updates().len(), extras.len());
    let calls = fs::read_to_string(trace)?;
    // The settings, by which a later look knows that the answer stands, and three.
    assert_eq!(calls.matches("built-in: git ").count(), 4, "{calls}");
    assert!(calls.contains("check-ignore --no-index -z --stdin"));
    assert!(!calls.contains("excluded-user-data"));
    Ok(())
}

#[test]
fn first_ignored_extra_seeds_but_a_known_absence_is_a_real_addition() -> io::Result<()> {
    let repo = Repo::new();
    repo.write(".gitignore", "out/\n");
    repo.write("out/input", "first");
    let mut e = repo.start(Ledger::default())?;
    e.start()?;
    let id = e.ledger.intern(b"out/input")?;
    e.listing.set_extras(&[id]);
    let pass = e.stage(&full(), 1)?;
    assert_eq!(pass.revision().number(), None);
    assert_eq!(e.ledger.hash(id), Content::Unknown);
    e.apply(pass)?;
    assert!(matches!(e.ledger.hash(id), Content::Present(_)));
    fs::remove_file(repo.0.join("out/input"))?;
    let pass = e.stage(&full(), 2)?;
    assert_eq!(pass.revision().number(), Some(1));
    e.apply(pass)?;
    assert_eq!(e.ledger.hash(id), Content::Absent);
    repo.write("out/input", "first");
    let pass = e.stage(&full(), 3)?;
    assert_eq!(pass.revision().number(), Some(2));
    assert!(pass.revision().changes()[0].ignored);
    e.apply(pass)?;
    assert!(matches!(e.ledger.hash(id), Content::Present(_)));
    Ok(())
}

#[test]
fn restored_ignored_membership_waits_for_exact_inputs() -> io::Result<()> {
    let repo = Repo::new();
    repo.write(".gitignore", "out/\n");
    repo.write("out/input", "restored");
    let mut first = repo.start(Ledger::default())?;
    let id = first.ledger.intern(b"out/input")?;
    first.listing.set_extras(&[id]);
    first.start()?;
    let rows = first.ledger.present().map(|id| {
        (
            first.ledger.paths().require(id).unwrap(),
            first.ledger.record(id).unwrap().clone(),
        )
    });
    let mut e = repo.start(Ledger::restore(7, rows)?)?;
    e.start()?;
    assert_eq!(e.ledger.number(), 7);
    assert_eq!(e.hash("out/input"), Content::Unknown);
    assert_eq!(e.listing.below(&e.ledger, "")?, ["./"]);
    let stale = e.stage(&full(), 1)?;
    assert!(stale.revision().changes().is_empty());
    e.listing.set_extras(&[]);
    assert!(e.apply(stale).is_err());
    let pass = e.stage(&hints(&[]), 2)?;
    assert_eq!(pass.revision().number(), Some(8));
    assert_eq!(pass.revision().changes().len(), 1);
    assert!(pass.revision().changes()[0].ignored);
    e.apply(pass)?;
    assert_eq!(e.hash("out/input"), Content::Absent);
    Ok(())
}
