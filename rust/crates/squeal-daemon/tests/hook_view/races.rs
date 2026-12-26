use super::*;
use daemon::hook_read::Command;
use std::fs;

const PASS: &str = "import test from 'node:test';test('works',()=>{});";
fn settled(h: &daemon::registration::Handle) {
    wait(|| {
        h.hook_status(end())
            .unwrap()
            .files
            .first()
            .is_some_and(|f| f.phase == Some(squeal_scheduler::Phase::Settled))
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn denial_requires_install_and_both_guards_at_spend() {
    let repo = Repo::live(PASS, true);
    let config = repo.root.join("squeal.config.json");
    let policy = fs::read_to_string(&config).unwrap().replacen(
        '{',
        r#"{"testCommand":{"denyWhenCurrent":true},"#,
        1,
    );
    fs::write(&config, policy).unwrap();
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    settled(&h);
    let pin = consumer(&repo);
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let event = squeal_hooks::Event::Before {
        tool: "Bash".into(),
        command: Some(format!("{node} --test x.test.mjs").into()),
        cwd: ".".into(),
        stays: false,
    };
    let request = || Command {
        session: &repo.root,
        event: &event,
        harness: Harness::ClaudeCode,
    };
    let cut = owner.fresh(end()).unwrap();
    let (_, guard) = cut
        .command(&pin, 200, None, live(), request())
        .unwrap()
        .unwrap();
    write(&repo, |tx, id| {
        tx.execute(
            "INSERT INTO meta VALUES('awaiting-install.'||?1,'true')",
            [id],
        )
    });
    assert!(!repo.read(|tx| guard.revalidate(tx)));
    assert!(
        cut.command(&pin, 200, None, live(), request())
            .unwrap()
            .is_none()
    );
    write(&repo, |tx, id| {
        tx.execute("DELETE FROM meta WHERE key='awaiting-install.'||?1", [id])
    });
    let (deny, guard) = cut
        .command(&pin, 200, None, live(), request())
        .unwrap()
        .unwrap();
    assert_eq!(deny.revision, cut.evidence().revision);
    guard.recheck(&owner).unwrap();
    let winner = pin.clone();
    assert!(write(&repo, move |tx, _| {
        if !guard.revalidate(tx)? || !deny.guard.check(tx)? {
            return Ok(false);
        }
        consumers::apply(
            tx,
            &[winner.patch(tx, consumers::Change::Deny(deny.revision))?],
        )
    }));
    assert!(
        cut.command(&pin, 200, None, live(), request())
            .unwrap()
            .is_none()
    );
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn peer_growth_blocks_an_already_projected_answer() {
    let repo = Repo::live(
        r#"import test from 'node:test';
        import path from 'node:path';
        test('loads', async () => {
          const name = path.basename(process.cwd());
          await import('./' + name + '.mjs');
        });"#,
        true,
    );
    let peer = repo.linked();
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    settled(&h);
    let pin = consumer(&repo);
    let cut = owner.fresh(end()).unwrap();
    let (_, guard) = cut
        .project(&pin, 200, None, live(), |_, input| {
            let local = input.closures[0].as_ref().unwrap();
            assert!(local.contains(&"repo.mjs".into()));
            assert!(!local.contains(&"peer.mjs".into()));
            Ok(())
        })
        .unwrap();
    let other = pool.start(settings(&peer)).unwrap();
    wait(|| repo.read(daemon::inventory::stamp) > cut.evidence().growth.unwrap());
    assert_refused(h.confirm(cut.evidence(), end()));
    assert!(guard.recheck(&owner).is_err());
    assert!(!repo.read(|tx| guard.revalidate(tx)));
    assert!(cut.project(&pin, 200, None, live(), |_, _| Ok(())).is_err());
    other.retire(end()).unwrap();
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn unnumbered_withdrawal_survives_revert_and_invalidates_the_guard() {
    let repo = Repo::live(PASS, true);
    fs::write(repo.root.join(".gitignore"), "node_modules/\nother/*\n").unwrap();
    let dir = repo.root.join("other");
    fs::create_dir(&dir).unwrap();
    write(&repo, |tx, _| {
        tx.execute(
            "INSERT INTO meta(key,value) VALUES ('observed.app',?)",
            [r#"{"x.test.mjs":["other/"]}"#],
        )
    });
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    settled(&h);
    let pin = consumer(&repo);
    let cut = owner.fresh(end()).unwrap();
    let (_, guard) = cut
        .project(&pin, 200, None, live(), |_, i| {
            assert!(i.evidence.files[0].current);
            Ok(())
        })
        .unwrap();
    let before = cut.evidence();
    fs::write(dir.join("entry"), "new").unwrap();
    // Wait for full reconciliation on both sides of the revert. A fresh
    // projection can refuse while the changed file is still running.
    let after = h.evidence(end()).unwrap();
    assert_eq!(before.revision, after.revision);
    assert_ne!(before.files[0].key, after.files[0].key);
    assert!(before.withdrawals < after.withdrawals);
    assert!(guard.recheck(&owner).is_err());
    assert!(!repo.read(|tx| guard.revalidate(tx)));
    fs::remove_file(dir.join("entry")).unwrap();
    let reverted = h.evidence(end()).unwrap();
    assert_eq!(before.revision, reverted.revision);
    assert_eq!(before.files[0].key, reverted.files[0].key);
    assert!(after.withdrawals < reverted.withdrawals);
    assert_refused(h.confirm(before, end()));
    assert!(guard.recheck(&owner).is_err());
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn same_ms_consumer_and_restarted_registration_cannot_inherit_a_guard() {
    let repo = Repo::live(PASS, false);
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    assert!(owner.fresh(std::time::Instant::now()).is_err());
    let cut = owner.fresh(end()).unwrap();
    let pin = consumer(&repo);
    let (_, guard) = cut.project(&pin, 200, None, live(), |_, _| Ok(())).unwrap();
    let replacement = consumer(&repo);
    assert!(pin.generation() != replacement.generation());
    assert!(!repo.read(|tx| guard.revalidate(tx)));
    let (_, guard) = cut
        .project(&replacement, 200, None, live(), |_, _| Ok(()))
        .unwrap();
    h.retire(end()).unwrap();
    assert!(!repo.read(|tx| guard.revalidate(tx)));
    let next = pool.start(s.clone()).unwrap();
    let successor = Owner::bind(&repo.scratch, &next, &s, next.incarnation()).unwrap();
    assert!(guard.recheck(&successor).is_err());
    assert!(Owner::bind(&repo.scratch, &next, &s, h.incarnation()).is_err());
    next.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn policy_must_still_match_at_submission() {
    let repo = Repo::live(PASS, false);
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    let cut = owner.fresh(end()).unwrap();
    let pin = consumer(&repo);
    let (_, guard) = cut.project(&pin, 200, None, live(), |_, _| Ok(())).unwrap();
    fs::write(
        repo.root.join("squeal.config.json"),
        r#"{"stop":{"requireSlowSuite":true}}"#,
    )
    .unwrap();
    assert!(guard.recheck(&owner).is_err());
    assert!(cut.project(&pin, 200, None, live(), |_, _| Ok(())).is_err());
    h.retire(end()).unwrap();
}

// A dirty owner can refuse immediately. Timeouts and other errors are not evidence.
fn assert_refused(result: std::io::Result<bool>) {
    match result {
        Ok(equal) => assert!(!equal),
        Err(e) => assert_eq!(e.kind(), std::io::ErrorKind::WouldBlock),
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn the_original_external_reaches_both_coverage_and_the_immediate_job() {
    let repo = Repo::live(PASS, false);
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    let deadline = end();
    let cut = owner.fresh(deadline).unwrap();
    let pin = consumer(&repo);
    let (rev, guard, external) = cut
        .project_with_external(
            &pin,
            200,
            None,
            live(),
            |e| e.existing(&repo.scratch, &pin, deadline),
            |tx, i, existing| {
                i.external.warning(
                    tx,
                    &pin,
                    &i.status,
                    Some((&existing, i.closures)),
                    &"squeal".into(),
                    false,
                )?;
                Ok(i.status.revision)
            },
        )
        .unwrap();
    assert!(write(&repo, move |tx, id| Ok(guard.revalidate(tx)?
        && external.worktree() == id
        && external.status(tx, &pin, None)?.revision == rev)));
    h.retire(end()).unwrap();
}
