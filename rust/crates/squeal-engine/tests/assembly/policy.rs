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
