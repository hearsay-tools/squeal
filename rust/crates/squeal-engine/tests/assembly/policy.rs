use super::*;
use squeal_scheduler::Placement;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn policy_reload_cannot_reuse_a_run_id_or_lose_the_queue() {
    let t = Scratch::new("reload");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let first = result(&mut e, 0);
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"runner":{"tierSize":2},"coverage":{"enabled":false}}"#);
    t.write("n.mjs", "export default 4;");
    e.reconcile();
    let second = result(&mut e, 1);
    assert!(first.seq < second.seq);
    assert_ne!(first.run.run_id, second.run.run_id);
    assert_eq!(second.files[0].states[0].outcome, Outcome::Fail);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn named_request_uses_promoted_route_not_background() {
    let t = Scratch::new("request");
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}"#,
    );
    let mut reg = t.reg();
    reg.background = Placement::Remote(Some(1));
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.status().ready
    });
    assert_eq!(e.status().files[0].phase, None);
    e.request(&[e.status().files[0].file.clone()], 10).unwrap();
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn writer_delay_after_completion_scan_cannot_hide_a_listing_edit() {
    let t = Scratch::new("wait");
    fs::create_dir(t.0.join("repo/dir")).unwrap();
    t.write(".gitignore", "dir/\n");
    let evidence = object! {"observed"=>array![object!{"testFile"=>object!{"project"=>"app","path"=>"a.test.mjs"},"paths"=>array![],"directories"=>array!["dir"]}]};
    let mut e = block(
        &t,
        Seed {
            observed: Some(evidence),
            ..Seed::default()
        },
    );
    fs::write(t.0.join("tmp/done"), "").unwrap();
    until(|| {
        e.step(0, 1000).unwrap();
        if let Some((id, w)) = e.pending() {
            if matches!(w, Write::Inventory(_)) {
                t.write("dir/name", "value");
                e.ack(id).unwrap();
                return true;
            }
            e.ack(id).unwrap();
        }
        false
    });
    assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn changes_during_writer_wait_keep_status_uncertain_until_reconciled() {
    let t = Scratch::new("pending");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        e.step(0, 1000).unwrap();
        if let Some((id, w)) = e.pending() {
            if matches!(w, Write::Results(_)) {
                t.write("n.mjs", "export default 4;");
                e.reconcile();
                e.step(5, 1005).unwrap();
                assert_eq!(id, e.pending().unwrap().0);
                e.ack(id).unwrap();
                return true;
            }
            e.ack(id).unwrap();
        }
        false
    });
    assert!(!e.status().files[0].current);
    let next = result(&mut e, 5);
    assert_eq!(next.files[0].states[0].outcome, Outcome::Fail);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn named_group_quiet_boundary() {
    let t = Scratch::new("group");
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"checks":[{"name":"later","runner":"nodeTest","at":"edit","quietMs":50}]}"#);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.status().ready
    });
    t.write("n.mjs", "export default 3;");
    e.reconcile();
    until(|| {
        pump(&mut e, 1);
        e.status().ready && e.status().revision > 0
    });
    assert_eq!(e.step(50, 1_050).unwrap(), 51);
    assert!(!e.status().running);
    assert_eq!(result(&mut e, 51).files[0].states[0].outcome, Outcome::Fail);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn shutdown_during_a_run_does_not_wait_for_its_normal_deadline() {
    let t = Scratch::new("shutdown");
    let e = block(&t, Seed::default());
    let started = Instant::now();
    e.shutdown().unwrap();
    assert!(started.elapsed() < Duration::from_secs(4));
}

#[test]
fn rejects_oversize_or_nonregular_policy_instead_of_inheriting_defaults() {
    let t = Scratch::new("bad");
    let file = t.0.join("repo/squeal.config.json");
    t.write(
        "squeal.config.json",
        &format!("{{}}{}", " ".repeat(1024 * 1024)),
    );
    assert!(WorktreeEngine::start(t.reg(), Seed::default(), 0).is_err());
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    assert!(WorktreeEngine::start(t.reg(), Seed::default(), 0).is_err());
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn two_projects_share_one_worktree_but_not_test_keys_or_ownership() {
    let t = Scratch::new("multi");
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"one","include":["**/*.test.mjs"]},{"name":"two","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let a = result(&mut e, 0);
    let b = result(&mut e, 0);
    assert_ne!(a.files[0].file.project, b.files[0].file.project);
    assert_ne!(a.files[0].key, b.files[0].key);
    assert_eq!(e.status().files.len(), 2);
    assert!(e.status().files.iter().all(|f| f.current));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn overload_defers_group_until_budget_then_unused_bound_fires() {
    let t = Scratch::new("load");
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"checks":[{"name":"later","runner":"nodeTest","at":"edit","limits":{"deferUnderLoad":{"maxDeferMs":55,"maxLoadPerCpu":2}}}]}"#);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    e.set_load_per_cpu(3.0).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.status().ready
    });
    pump(&mut e, 0);
    assert_eq!(e.step(54, 1054).unwrap(), 55);
    assert!(!e.status().running);
    assert_eq!(result(&mut e, 55).files[0].decision, Decision::Accepted);
    e.set_unused(true);
    until(|| {
        pump(&mut e, 1_800_055);
        e.status().idle_due
    });
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn group_offer_honors_per_file_worker_minimum() {
    use squeal_scheduler::{Allocation, Grant};
    let t = Scratch::new("capacity");
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"checks":[{"name":"later","runner":"nodeTest","at":"edit","limits":{"maxWorkers":3}}]}"#);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.status().ready
    });
    e.step_with(
        0,
        1000,
        |ask| {
            assert_eq!(ask.least, 3);
            Some(Grant::local(2))
        },
        |_| {},
    )
    .unwrap();
    assert!(e.active_tier().is_none());
    e.step_with(0, 1000, |_| Some(Grant::local(3)), |_| {})
        .unwrap();
    assert_eq!(e.active_tier().unwrap().allocation, Allocation::Local(3));
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn admission_hold_survives_reload_without_suspending_watch() {
    let t = Scratch::new("hold");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    e.hold_until(Some(100));
    until(|| {
        pump(&mut e, 0);
        e.status().ready
    });
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"runner":{"tierSize":2},"coverage":{"enabled":false}}"#);
    t.write("n.mjs", "export default 4;");
    e.reconcile();
    until(|| {
        pump(&mut e, 1);
        e.status().ready
    });
    assert!(e.status().revision > 0);
    assert_eq!(e.step(99, 1099).unwrap(), 100);
    assert!(e.active_tier().is_none());
    assert_eq!(
        result(&mut e, 100).files[0].states[0].outcome,
        Outcome::Fail
    );
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn estimate_counts_acknowledged_whole_file_or_cases_once() {
    use squeal_engine::outcomes::Check;
    let t = Scratch::new("estimate");
    t.write("a.test.mjs", "import test from 'node:test';import './n.mjs';test('a',()=>new Promise(r=>setTimeout(r,25)));test('b',()=>{})");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    result(&mut e, 0);
    let file = e.status().files.pop().unwrap();
    let known = file.known.unwrap();
    let mut whole = 0.;
    let mut cases = 0.;
    for s in &known.states {
        match s.check {
            Check::File => whole = s.duration_ms.unwrap(),
            Check::Test(_) => cases += s.duration_ms.unwrap(),
        }
    }
    assert!(whole > 0. && cases > 0.);
    t.write("n.mjs", "export default 2;");
    e.reconcile();
    until(|| {
        pump(&mut e, 10);
        e.active_tier().is_some()
    });
    assert_eq!(
        e.active_tier().unwrap().estimated_end,
        10. + whole.max(cases).ceil()
    );
    e.shutdown().unwrap();

    // Older rows can have only overhead in the file check, or missing times.
    for (file_ms, case_ms, expected) in [
        (Some(1.), Some(2.25), 5.),
        (None, Some(2.25), 5.),
        (Some(4.5), None, 5.),
        (None, None, 0.),
    ] {
        let mut history = known.clone();
        for s in &mut history.states {
            s.duration_ms = if s.check == Check::File {
                file_ms
            } else {
                case_ms
            };
        }
        let seed = Seed {
            known: vec![(file.file.clone(), history)],
            ..Seed::default()
        };
        let mut e = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
        until(|| {
            pump(&mut e, 0);
            e.active_tier().is_some()
        });
        assert_eq!(e.active_tier().unwrap().estimated_end, expected);
        e.shutdown().unwrap();
    }
}
