//! 032-961: a fresh request need not wait for an earlier failed wake.
use super::*;

fn denied(t: &Scratch, clock: Arc<AtomicI64>) -> WorktreeEngine {
    let mut e = machine_with(t, clock.clone(), single());
    result(&mut e, 0);
    clock.store(601, SeqCst);
    until_in(4, || operations(t).contains("sleep"));
    fs::write(t.0.join("fail-wake"), "").unwrap();
    t.write("a.test.mjs", "export default 2;");
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 1000).is_none());
        e.control().problem.is_some()
    });
    assert_eq!(operations(t), "acquire\nsleep\nwake\n");
    e
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn fresh_demand_reaches_the_machine_before_lane_backoff() {
    for edit in [false, true] {
        let t = Scratch::new("early-wake");
        let clock = Arc::new(AtomicI64::new(0));
        let mut e = denied(&t, clock.clone());
        fs::remove_file(t.0.join("fail-wake")).unwrap();
        clock.store(1500, SeqCst);
        if edit {
            t.write("a.test.mjs", "export default 3;");
        } else {
            e.retry_failed();
        }
        e.reconcile();
        let mut body = None;
        until(|| {
            body = pump(&mut e, 2500);
            body.is_some() || e.step(2500, 3500).unwrap() > 2510 && e.control().problem.is_some()
        });
        assert_eq!(operations(&t), "acquire\nsleep\nwake\nwake\n");
        assert_eq!(body.unwrap().files[0].remote.as_deref(), Some("cmd:one"));
        e.shutdown().unwrap();
    }
}
