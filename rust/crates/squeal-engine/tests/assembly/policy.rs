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
