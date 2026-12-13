use super::*;
use squeal_scheduler::Placement;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn pending_nudge_obeys_stop_moment_and_load_but_a_group_request_releases_it() {
    use squeal_scheduler::{Allocation, Kind};
    let t = Scratch::new("required");
    t.write(
        "squeal.config.json",
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
        "baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},
        "checks":[{"name":"suite","runner":"nodeTest","at":"stop",
        "limits":{"deferUnderLoad":{"maxDeferMs":20,"maxLoadPerCpu":2}}}]
    }"#,
    );
    let mut reg = t.reg();
    reg.promoted = Placement::Remote(Some(1)); // File promotion would not run here.
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    let groups = ["suite".into()];
    assert!(e.request_groups(&groups).is_err());
    until(|| {
        pump(&mut e, 0);
        e.control().ready
    });
    e.nudge_pending();
    pump(&mut e, 0);
    assert_eq!(e.status().files[0].phase, Some(Phase::Queued));
    e.set_load_per_cpu(3.).unwrap();
    e.set_idle(true);
    e.nudge_pending();
    assert_eq!(e.step(0, 1000).unwrap(), 20);
    assert!(e.quiet().unwrap());
    e.nudge_pending();
    assert_eq!(e.step(1, 1001).unwrap(), 20);
    assert!(e.control().quiet);
    assert_eq!(e.request_groups(&groups).unwrap(), 1);
    until(|| {
        pump(&mut e, 1);
        e.control().executing
    });
    let tier = e.active_tier().unwrap();
    assert_eq!(tier.kind, Kind::Slow);
    assert_eq!(tier.allocation, Allocation::Unleased);
    assert_eq!(result(&mut e, 1).files[0].decision, Decision::Accepted);
    assert_eq!(e.request_groups(&groups).unwrap(), 0);
    e.shutdown().unwrap();
}
