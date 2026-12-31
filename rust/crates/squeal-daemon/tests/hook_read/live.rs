use super::*;
use squeal_hooks::news::CheckId;
use std::fs;

#[test]
#[ignore = "requires paired Node executables"]
fn pending_then_paired_stop_and_news_never_downgrades_a_failed_refresh() {
    let repo = Repo::live(BLOCK, false);
    configure(
        &repo,
        r#""checks":[{"name":"suite","runner":"nodeTest","at":"stop"}],"complexity":{"enabled":false},"lint":{"enabled":false}"#,
    );
    let _guard = daemon::launch::ServerGuard::acquire(&repo.scratch).unwrap();
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let pin = consumer(&repo);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    let command = "sq".into();
    let req = request(&pin, &command);
    h.evidence(end()).unwrap();
    h.request_groups(&["suite"], end()).unwrap();
    wait(|| h.temp().join("starts").exists());
    req.observe(
        &repo.scratch,
        Mode::Pending(&owner),
        live(),
        Plan::Facts,
        |step| {
            let facts = step.facts.as_ref().unwrap();
            assert!(!facts.fresh && !facts.fast.current_failure && facts.fast.lane_pending);
            assert_eq!(facts.required().open_tests, ["suite"]);
            assert!(step.delta.is_none());
            step.recheck()
        },
    )
    .unwrap();
    assert!(
        req.observe(
            &repo.scratch,
            Mode::Pending(&owner),
            live(),
            Plan::News(news(Event::Peek)),
            |_| -> std::io::Result<()> { panic!("inspection prepared news") }
        )
        .is_err()
    );
    fs::write(h.temp().join("go"), "").unwrap();
    wait(|| h.last().is_ok_and(|o| o.notifications > 0));
    let plan = Plan::Both(news(Event::Stop));
    req.observe(&repo.scratch, Mode::Fresh(&owner), live(), plan, |step| {
        let facts = step.facts.as_ref().unwrap();
        assert!(facts.fresh && facts.fast.current_failure);
        assert_eq!(facts.required().untold_tests, ["suite"]);
        let [CheckId::Test { full_name, .. }] = step.untold.as_slice() else {
            panic!("expected one untold test")
        };
        assert_eq!(full_name, "works");
        let d = step.delta.as_ref().unwrap();
        assert_eq!(d.status.revision, step.status.revision);
        let text = d.prepared.text.as_ref().unwrap().as_str().unwrap();
        assert!(d.prepared.vote && text.contains("works"));
        assert!(d.missing.is_empty());
        step.recheck()
    })
    .unwrap();
    let down = || Presence::down(squeal_presence::Down::default());
    assert!(
        req.observe(
            &repo.scratch,
            Mode::Fresh(&owner),
            down(),
            Plan::Facts,
            |_| -> std::io::Result<()> { panic!("unavailable proof fell back to history") }
        )
        .is_err()
    );
    req.observe(
        &repo.scratch,
        Mode::History(owner.environment()),
        down(),
        Plan::Facts,
        |step| {
            let facts = step.facts.as_ref().unwrap();
            assert!(!facts.fresh && !facts.fast.current_failure);
            assert!(step.untold.is_empty());
            assert_eq!(facts.required().open_tests, ["suite"]);
            step.recheck()
        },
    )
    .unwrap();
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn uncovered_edit_is_probed_before_sql_and_checked_again_before_offer() {
    let repo = Repo::live("import test from 'node:test';test('green',()=>{});", true);
    configure(
        &repo,
        r#""delivery":{"uncoveredEdits":true},"complexity":{"enabled":false},"lint":{"enabled":false}"#,
    );
    let _guard = daemon::launch::ServerGuard::acquire(&repo.scratch).unwrap();
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| {
        h.hook_status(end()).is_ok_and(|e| {
            e.files
                .first()
                .is_some_and(|f| f.phase == Some(squeal_scheduler::Phase::Settled))
        })
    });
    let pin = write(&repo, |tx, id| {
        Ok(consumers::open_at_stop(
            tx,
            &consumers::Key::new(id, "s", "main")?,
            &consumers::Facts::new(100, Harness::ClaudeCode),
        )?
        .unwrap())
    });
    let path = repo.root.join("peer.mjs");
    fs::write(&path, "export default 2;").unwrap();
    let command = "sq".into();
    let req = request(&pin, &command);
    crate::late::beside_edit(|| {
        req.observe(
            &repo.scratch,
            Mode::Fresh(&owner),
            live(),
            Plan::News(news(Event::Tool)),
            |step| {
                assert!(step.facts.is_none());
                let d = step.delta.as_ref().unwrap();
                let text = d.prepared.text.as_ref().unwrap().as_str().unwrap();
                assert!(text.contains("No result for peer.mjs"), "{text}");
                step.recheck()?;
                fs::remove_file(&path)?;
                assert_eq!(
                    step.recheck().unwrap_err().to_string(),
                    "edited paths changed"
                );
                Ok(())
            },
        )
    });
    h.retire(end()).unwrap();
}

/// 032-606: the hook asked while the file was queued, and read the store after
/// its run had started. The evidence moved. Nothing is wrong with the store.
#[test]
#[ignore = "requires paired Node executables"]
fn a_run_that_starts_beside_the_read_is_no_damage() {
    let repo = Repo::live(BLOCK, true);
    let _guard = daemon::launch::ServerGuard::acquire(&repo.scratch).unwrap();
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let pin = consumer(&repo);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    let phase = |cut: &daemon::hook_read::Cut<'_>| cut.evidence().files[0].phase;
    let cut = owner.fresh(end()).unwrap();
    assert_eq!(phase(&cut), Some(squeal_scheduler::Phase::Queued));
    wait(|| h.temp().join("starts").exists());
    // The claim, which an engine writes only for a live registration.
    write(&repo, |tx, id| {
        let sql = "UPDATE main.test_file_keys SET pending='running' WHERE worktree_id=?";
        assert_eq!(tx.execute(sql, [id])?, 1);
        Ok(())
    });
    let read = |cut: daemon::hook_read::Cut<'_>| {
        cut.project(&pin, 200, None, live(), |_, i| {
            Ok(i.status.raw["testFilesByPhase"]["running"].as_i64())
        })
        .map(|(running, _)| running)
    };
    let error = read(cut).unwrap_err();
    assert_eq!(error.to_string(), "a run started or ended");
    assert_eq!(read(owner.fresh(end()).unwrap()).unwrap(), Some(1));
    fs::write(h.temp().join("go"), "").unwrap();
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn edited_post_confirms_dispatch_but_not_result_or_disk_movement() {
    edited_post(false);
}

#[test]
#[ignore = "requires paired Node executables"]
fn edited_post_never_offers_queued_hold_end_counts_after_dispatch() {
    edited_post(true);
}

fn edited_post(ended_hold: bool) {
    let repo = Repo::live("import test from 'node:test';test('works',()=>{});", true);
    configure(
        &repo,
        r#""complexity":{"enabled":false},"lint":{"enabled":false}"#,
    );
    let _guard = daemon::launch::ServerGuard::acquire(&repo.scratch).unwrap();
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let pin = write(&repo, move |tx, id| {
        let mut facts = consumers::Facts::new(100, Harness::ClaudeCode);
        if ended_hold {
            let ended = squeal_json::object! {"cause"=>"merge"};
            facts
                .holds
                .push(squeal_json::object! {"id"=>"merge", "ended"=>ended});
        }
        Ok(consumers::open_at_stop(tx, &consumers::Key::new(id, "s", "main")?, &facts)?.unwrap())
    });
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| {
        h.hook_status(end()).is_ok_and(|e| {
            e.files
                .first()
                .is_some_and(|f| f.phase == Some(squeal_scheduler::Phase::Settled))
        })
    });
    fs::write(repo.root.join("x.test.mjs"), BLOCK).unwrap();
    let command = "sq".into();
    crate::late::beside_edit(|| {
        request(&pin, &command).observe(
            &repo.scratch,
            Mode::Fresh(&owner),
            live(),
            Plan::News(news(Event::Tool)),
            |step| {
                assert_eq!(
                    step.status.raw["testFilesByPhase"]["queued"].as_i64(),
                    Some(1)
                );
                wait(|| h.temp().join("starts").exists());
                assert!(matches!(
                    h.hook_status(end())?.files[0].phase,
                    Some(squeal_scheduler::Phase::Running(_))
                ));
                let prepared = &step.delta.as_ref().unwrap().prepared;
                if ended_hold {
                    let text = prepared.text.as_ref().unwrap().as_str().unwrap();
                    assert!(text.contains("1 test file queued"), "{text}");
                    assert_eq!(step.recheck().unwrap_err().to_string(), "engine changed");
                    return Ok(());
                }
                assert!(prepared.text.is_none(), "{:?}", prepared.text);
                step.recheck()?;
                // Exercise the immediate guard while this very flight is
                // running. None of its other inputs can be normalized.
                let mut db = repo.fault_db();
                for sql in [
                    "UPDATE main.test_file_keys SET key=NULL",
                    "UPDATE main.test_file_keys SET key='other'",
                    "UPDATE main.test_file_keys SET revision=revision+1",
                    "UPDATE meta SET value='changed' WHERE key LIKE 'dev.ledger.%.stamp'",
                    "UPDATE main.known_states SET summary='other'",
                ] {
                    let tx = db.transaction().unwrap();
                    assert!(tx.execute(sql, []).unwrap() > 0);
                    assert!(!step.guard.revalidate(&tx).unwrap_or(false), "{sql}");
                    tx.rollback().unwrap();
                }
                step.recheck()?;
                fs::write(h.temp().join("go"), "")?;
                wait(|| h.last().is_ok_and(|o| o.notifications > 0));
                assert!(step.recheck().is_err());
                Ok(())
            },
        )
    });
    request(&pin, &command)
        .observe(
            &repo.scratch,
            Mode::Fresh(&owner),
            live(),
            Plan::News(news(Event::Tool)),
            |step| {
                if ended_hold {
                    step.recheck()?;
                    let prepared = &step.delta.as_ref().unwrap().prepared;
                    let text = prepared.text.as_ref().unwrap().as_str().unwrap();
                    assert!(text.contains("0 test files queued, 1 running"), "{text}");
                    assert!(!text.contains("1 test file queued"));
                    fs::write(h.temp().join("go"), "")?;
                    return Ok(());
                }
                fs::write(repo.root.join("x.test.mjs"), "")?;
                assert!(step.recheck().is_err());
                Ok(())
            },
        )
        .unwrap();
    h.retire(end()).unwrap();
}
