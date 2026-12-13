use super::*;
use daemon::{context, registration::evidence::Evidence};
use engine_fixture::{Repo, end, settings, single_slot, wait};
use squeal_hooks::header::Rest;
use squeal_presence::DaemonView;
use squeal_states::model::{CheckId, Kind, Outcome, TestFileRef};

// One real, settled file. Row 111 supplies this pair of proofs to assembly.
fn project<'a>(
    tx: &Transaction<'_>,
    pin: &Pin,
    ext: &External,
    policy: &'a Policy,
    e: &Evidence,
) -> Result<stop_facts::Facts<'a>> {
    let (status, tests) = if e.fresh {
        let f = &e.files[0];
        assert!(f.keyed && f.current);
        let run = f.known.as_ref().unwrap();
        let checks: Vec<_> = run
            .checks
            .iter()
            .map(|r| test_news::CheckProof {
                check: &r.check,
                outcome: r.outcome,
            })
            .collect();
        let proof = test_news::Proof {
            worktree: ext.worktree(),
            revision: e.revision,
            growth: e.growth.unwrap(),
            files: &[test_news::FileProof {
                project: &f.project,
                path: &f.path,
                key: Some(&f.key),
                current: true,
                phase: f.phase,
                known: Some(test_news::RunProof {
                    producer: &run.run.worktree,
                    run: &run.run.run_id,
                    revision: run.run.revision,
                    key: run.key.as_deref(),
                    checks: &checks,
                }),
            }],
        };
        let (file, k) = daemon::results::load(tx, ext.worktree())?.pop().unwrap();
        let ids: Vec<_> = k
            .states
            .iter()
            .map(|s| {
                let (kind, full_name) = match &s.check {
                    squeal_engine::outcomes::Check::Test(n) => {
                        (Kind::Test, Some(n.as_str().unwrap().to_owned()))
                    }
                    _ => (Kind::File, None),
                };
                CheckId {
                    kind,
                    project: file.project.clone(),
                    test_path: file.path.clone(),
                    full_name,
                }
            })
            .collect();
        let current: Vec<_> = k
            .states
            .iter()
            .zip(&ids)
            .map(|(s, check)| context::CheckProof {
                check,
                outcome: match s.outcome {
                    squeal_engine::outcomes::Outcome::Fail => Outcome::Fail,
                    squeal_engine::outcomes::Outcome::Pass => Outcome::Pass,
                    _ => panic!(),
                },
                fingerprint: s.fingerprint.as_ref().and_then(|v| v.as_str()),
                result_key: &f.key,
            })
            .collect();
        let fresh = context::Fresh {
            worktree: ext.worktree(),
            revision: e.revision,
            refined: true,
            files: &[context::FileProof {
                file: &file,
                key: Some(&f.key),
                pending: None,
                current: &current,
                closure: None,
                overrunning: false,
            }],
        };
        (
            ext.status(tx, pin, Some(&fresh))?,
            test_news::read(tx, pin, 50, Some(proof))?,
        )
    } else {
        (
            ext.status(tx, pin, None)?,
            test_news::read(tx, pin, 50, None)?,
        )
    };
    stop_facts::read(
        tx,
        policy,
        Inputs {
            pin,
            turn: 5,
            harness: Harness::Codex,
            endpoint: true,
            external: ext,
            status: &status,
            tests: &tests,
            roots: &TempRoots::new(&["/tmp"]),
            engine: Some(e),
        },
    )
}

#[test]
#[ignore = "requires paired Node executables"]
fn inspected_is_not_current_and_only_changed_told_fingerprints_hold() {
    let repo = Repo::live(
        "import test from 'node:test';test('red',()=>{throw Error('port 333')});",
        false,
    );
    let config = repo.root.join("squeal.config.json");
    let extra = r#"{"checks":[{"name":"suite","runner":"nodeTest","at":"stop"}],
        "stop":{"blockOnKnownFailures":true,"requireFullSuite":true,"maxHolds":3},"#;
    let text = fs::read_to_string(&config).unwrap().replacen('{', extra, 1);
    fs::write(config, text).unwrap();
    let _guard = ServerGuard::acquire(&repo.scratch).unwrap();
    let (owners, _) = single_slot(&repo);
    let settings = settings(&repo.root);
    let h = owners.start(settings.clone()).unwrap();
    let e = h.evidence(end()).unwrap();
    assert!(e.files[0].required);
    let env = WorktreeEnv::new(
        repo.root.clone(),
        h.temp().to_owned(),
        settings.home,
        settings.git,
        Some(settings.node),
        settings.env,
    )
    .unwrap();
    let alive = DaemonView::Alive {
        last_heartbeat_at: 50,
        short: None,
        stopping: None,
        late: None,
    };
    let ext = External::acquire(
        &repo.scratch,
        &env,
        50,
        None,
        Presence {
            header: alive.clone(),
            news: alive,
            rest: Rest::None,
            edit_down: None,
            started: Some(1),
            scanned: true,
            version: Some(daemon::VERSION.into()),
        },
        VtPattern::Node24_21,
        end(),
    )
    .unwrap();
    let policy = Policy::read(
        &env,
        &ext,
        &Sides {
            code: None,
            lint: false,
            not_measured: vec![],
        },
    )
    .unwrap();
    let id = ext.worktree().to_owned();
    let pin = commit(
        &repo.writer,
        Job::new("root", Priority::Edit, move |tx| {
            let key = Key::new(&id, "s", "main")?;
            let pin = consumers::open(
                tx,
                &key,
                &Origin::Register,
                &consumers::Facts::new(1, Harness::Codex),
            )?
            .consumer;
            Ok(pin)
        }),
    );
    h.request_groups(&["suite"], end()).unwrap();
    wait(|| h.hook_status(end()).unwrap().files[0].phase == Some(squeal_scheduler::Phase::Settled));
    let inspection = h.hook_status(end()).unwrap();
    let fresh = h.evidence(end()).unwrap();
    let rev = fresh.revision;
    let id = ext.worktree().to_owned();
    commit(
        &repo.writer,
        Job::new("root", Priority::Edit, move |tx| {
            tx.execute(
                "INSERT INTO checkpoints VALUES('all',?,?,'run-all','[]',1,2,'completed')",
                (&id, rev),
            )
        }),
    );
    let read = |e: &Evidence| {
        writer::snapshot(&repo.scratch, StoreKind::Main, |tx| {
            project(tx, &pin, &ext, &policy, e)
        })
        .unwrap()
    };
    let old = read(&inspection);
    assert!(!old.fast.current_failure && !old.fast.full_at_revision);
    assert_eq!(old.required().open_tests, ["suite"]);
    let f = read(&fresh);
    assert!(
        f.fast.current_failure
            && f.fast.full_at_revision
            && f.fast.require_full
            && f.fast.block_known
    );
    assert!(f.required().open_tests.is_empty());
    assert_eq!(f.required().max_holds, 3);
    assert!(!f.untold_indices().is_empty());
    assert!(
        writer::snapshot(&repo.scratch, StoreKind::Main, |tx| f
            .guard
            .revalidate(tx, &ext))
        .unwrap()
    );
    let initial = f.end_turn(false, None);
    let file = TestFileRef::new("app", "x.test.mjs");
    assert!(initial.owed.contains_key(&file.id().into()));
    assert!(f.end_turn(true, None).owed.is_empty());
    assert!(h.recheck(&fresh, end()).unwrap());
    let untold = f.required().untold_tests.to_vec();
    let p = pin.clone();
    commit(
        &repo.writer,
        Job::new("root", Priority::Edit, move |tx| {
            let tests = test_news::read(tx, &p, 51, None)?;
            let patch =
                squeal_hooks::news::plan(&tests.snapshot(&TempRoots::new(&["/tmp"])), None).patch;
            let patch = tests.prepare(patch)?;
            assert!(patch.view.commit(tx, &patch.updates, &[])?);
            Ok(())
        }),
    );
    assert!(
        !writer::snapshot(&repo.scratch, StoreKind::Main, |tx| f
            .guard
            .revalidate(tx, &ext))
        .unwrap()
    );
    let changed = commit(
        &repo.writer,
        Job::new("root", Priority::Edit, |tx| {
            tx.execute(
                "UPDATE consumer_views SET fingerprint=replace(fingerprint,'<port>','334')
            WHERE outcome='fail' AND instr(fingerprint,'<port>')>0",
                [],
            )
        }),
    );
    assert!(changed > 0);
    let told = read(&fresh);
    assert!(told.required().untold_tests.is_empty() && told.fast.current_failure);
    commit(
        &repo.writer,
        Job::new("root", Priority::Edit, |tx| {
            tx.execute(
                "UPDATE consumer_views SET fingerprint='different' WHERE outcome='fail'",
                [],
            )
        }),
    );
    let latest = read(&fresh);
    assert_eq!(latest.required().untold_tests, untold);
    let guard = latest.guard;
    h.retire(end()).unwrap();
    // Same signature and ownership as the immediate settlement check.
    let check = move |tx: &Transaction<'_>| guard.revalidate(tx, &ext);
    commit(
        &repo.writer,
        Job::new("root", Priority::Edit, move |tx| {
            assert!(check(tx)?);
            tx.execute("UPDATE test_file_keys SET key=NULL", [])?;
            assert!(!check(tx)?);
            Ok(())
        }),
    );
}
