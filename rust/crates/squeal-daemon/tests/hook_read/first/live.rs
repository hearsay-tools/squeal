use super::*;

const RED: &str = "import test from 'node:test';test('red',()=>{throw Error('fail')});";

fn with_owner(check: impl FnOnce(&Repo, &Owner<'_>, &daemon::registration::Handle, &ServerGuard)) {
    let repo = Repo::live(RED, false);
    configure(
        &repo,
        r#""checks":[{"name":"suite","runner":"nodeTest","at":"stop"}],"stop":{"blockOnKnownFailures":true,"requireFullSuite":true},"complexity":{"enabled":false},"lint":{"enabled":false}"#,
    );
    let guard = ServerGuard::acquire(&repo.scratch).unwrap();
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    h.evidence(end()).unwrap();
    h.request_groups(&["suite"], end()).unwrap();
    wait(|| {
        h.last()
            .is_ok_and(|o| o.ready && !o.running && o.notifications > 0)
    });
    check(&repo, &owner, &h, &guard);
}

fn refuse(
    why: &str,
    check: impl Fn(&Transaction<'_>, &Key, &FirstStop) -> Sql<()> + Send + 'static,
) {
    with_owner(|repo, owner, h, _| {
        let command = "sq".into();
        let k = key(repo, "fresh");
        let req = first(&k, &command);
        let absence = repo.read(|tx| k.absence(tx)).unwrap();
        let stop = req
            .fresh(owner, || Ok(live()))
            .unwrap()
            .recheck(201, || Ok(live()))
            .unwrap();
        rejected_as(why, repo, &k, move |tx, key| check(tx, key, &stop));
        assert!(repo.read(|tx| absence.current(tx, &k)));
        h.retire(end()).unwrap();
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn changed_revision_refuses_even_with_identical_keys() {
    refuse("results changed", move |tx, key, stop| {
        tx.execute(
            "INSERT INTO revisions SELECT ?1,coalesce(max(number),0)+1,201,NULL,0,'watch','[]'
             FROM revisions WHERE worktree_id=?1",
            [&key.identity().worktree_id],
        )?;
        let (opened, data) = open(tx, key, stop)?;
        stop.decide(tx, &opened, &data, |_| panic!("revision mismatch"))
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn unacknowledged_publication_refuses_at_the_same_revision() {
    refuse("inventory changed", move |tx, key, stop| {
        assert_eq!(
            tx.execute(
                "UPDATE meta SET value=lower(hex(randomblob(16)))||substr(value,33)
             WHERE key='dev.ledger.'||?||'.stamp'",
                [&key.identity().worktree_id],
            )?,
            1
        );
        let (opened, data) = open(tx, key, stop)?;
        stop.decide(tx, &opened, &data, |_| panic!("unacknowledged publication"))
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn final_refusal_rolls_back_the_real_pin_and_view() {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    let called = Arc::new(AtomicBool::new(false));
    let seen = called.clone();
    refuse(&Error::InvalidQuery.to_string(), move |tx, key, stop| {
        let (opened, data) = open(tx, key, stop)?;
        stop.decide(tx, &opened, &data, |d| {
            assert_eq!(d.confirmed.unwrap().known.len(), 1);
            seen.store(true, Ordering::Release);
            Err(Error::InvalidQuery)
        })
    });
    assert!(called.load(Ordering::Acquire));
}

#[test]
#[ignore = "requires paired Node executables"]
fn fresh_failure_and_retired_recording_match_their_committed_readers() {
    with_owner(|repo, owner, h, guard| {
        let s = settings(&repo.root);
        let command = "sq".into();
        let k = key(repo, "fresh");
        let req = first(&k, &command);
        let wrong_start = req.fresh(owner, || Ok(live())).unwrap();
        assert!(
            wrong_start
                .recheck(201, || Ok(Presence {
                    started: Some(51),
                    ..live()
                }))
                .is_err()
        );
        let (pin, json) = project(
            repo,
            &k,
            req.fresh(owner, || Ok(live()))
                .unwrap()
                .recheck(201, || Ok(live()))
                .unwrap(),
            |d| {
                assert_eq!(d.confirmed.unwrap().known.len(), 1);
                assert!(d.facts.fresh && d.facts.recorded.is_none());
                failure(&d.facts);
            },
        );
        let read = Request {
            turn: 0,
            ..request(&pin, &command)
        };
        read.observe(
            &repo.scratch,
            Mode::Fresh(owner),
            live(),
            Plan::Facts,
            |s| {
                assert_eq!(squeal_json::to_string(&s.status.raw), json);
                failure(s.facts.as_ref().unwrap());
                s.recheck()
            },
        )
        .unwrap();
        h.retire(end()).unwrap();
        assert!(req.fresh(owner, || panic!("sample before Fresh")).is_err());
        std::fs::write(repo.root.join("x.test.mjs"), "").unwrap();
        before_engine(&repo.scratch, &s, |env| {
            let history = History::private(&repo.scratch, env.root(), guard, 200, end()).unwrap();
            let k = key(repo, "history");
            let plan = first(&k, &command)
                .recorded_stop(&repo.scratch, env, &history, Ensure::Skipped)
                .unwrap();
            let stop = plan.recheck(201, || unreachable!()).unwrap();
            let (pin, json) = project(repo, &k, stop, |d| {
                assert!(!d.facts.fresh && d.confirmed.is_none());
                assert_eq!(d.facts.recorded.as_ref().unwrap().files.matched, 1);
                failure(&d.facts);
            });
            let read = Request {
                turn: 0,
                endpoint: false,
                ..request(&pin, &command)
            };
            read.observe(
                &repo.scratch,
                Mode::RecordedStop(env),
                history.after(201, Ensure::Skipped, false).unwrap(),
                Plan::Facts,
                |s| {
                    assert_eq!(squeal_json::to_string(&s.status.raw), json);
                    failure(s.facts.as_ref().unwrap());
                    s.recheck()
                },
            )
            .unwrap();
            let k = key(repo, "without-witness");
            let stop = first(&k, &command)
                .recorded_stop(&repo.scratch, env, &history, Ensure::Skipped)
                .unwrap()
                .recheck(201, || unreachable!())
                .unwrap();
            rejected(repo, &k, move |tx, key| {
                assert_eq!(
                    tx.execute("DELETE FROM meta WHERE key LIKE 'dev.results.%'", [])?,
                    1
                );
                let (opened, data) = open(tx, key, &stop)?;
                stop.decide(tx, &opened, &data, |_| panic!("unwitnessed match"))
            });
            Ok(())
        })
        .unwrap();
    });
}

fn failure(f: &daemon::stop_facts::Facts<'_>) {
    assert!(f.fast.current_failure && f.fast.registration_failures && f.fast.block_known);
    assert!(f.fast.require_full && !f.fast.full_at_revision);
    assert!(f.required().open_tests.is_empty());
    assert!(f.required().untold_tests.is_empty());
    assert!(f.untold_indices().is_empty());
    assert!(f.view(None).needs_tree());
}
