//! 032-752: no other runner can publish. The entire discovery backs off.
use super::*;

pub(super) fn failed(t: &Scratch, clock: Arc<AtomicI64>, js: bool) -> WorktreeEngine {
    if js {
        t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["a.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
        fs::write(t.0.join("fail-walk"), "").unwrap();
    } else {
        t.write("squeal.config.json",r#"{"pytest":[{"name":"py","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
        t.write("test_sample.py", "def test_case(): assert False\n");
        fs::write(t.0.join("fail-py-list"), "").unwrap();
    }
    let mut e = machine(t, clock);
    failed_at(&mut e, 0);
    e
}

fn failed_at(e: &mut WorktreeEngine, now: u64) {
    let before = e.listing_failures();
    until(|| {
        assert!(pump(e, now).is_none());
        e.listing_failures() > before
    });
}

pub(super) fn recovered(e: &mut WorktreeEngine, now: u64) {
    until(|| {
        let Some(b) = pump(e, now) else { return false };
        assert_eq!(b.files[0].remote.as_deref(), Some("cmd:one"));
        true
    });
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn timed_discovery_does_not_postpone_idle_sleep() {
    retry_before_sleep(false);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn timed_node_discovery_does_not_postpone_idle_sleep() {
    retry_before_sleep(true);
}

fn retry_before_sleep(js: bool) {
    let t = Scratch::new("solo-idle");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = failed(&t, clock.clone(), js);
    clock.store(500, SeqCst);
    failed_at(&mut e, 2000);
    assert_eq!(e.listing_failures(), 2);
    clock.store(601, SeqCst);
    until_in(4, || operations(&t).contains("sleep"));
    assert_eq!(operations(&t), "acquire\nsleep\n");
    e.shutdown().unwrap();
}

fn sleeping(js: bool) {
    let t = Scratch::new("solo-sleep");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = failed(&t, clock.clone(), js);
    clock.store(601, SeqCst);
    until_in(4, || operations(&t).contains("sleep"));
    fs::remove_file(t.0.join(if js { "fail-walk" } else { "fail-py-list" })).unwrap();
    let now = 180_000;
    until(|| {
        assert!(pump(&mut e, now).is_none());
        assert_eq!(operations(&t), "acquire\nsleep\n");
        e.step(now, 1000 + now as i64).unwrap() > now + 10
    });
    e.retry_failed();
    recovered(&mut e, now);
    assert_eq!(operations(&t), "acquire\nsleep\nwake\n");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn lone_pytest_waits_for_a_request() {
    sleeping(false);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn lone_node_test_waits_for_a_request() {
    sleeping(true);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_wakes_discovery_and_reopens_automatic_retries() {
    let t = Scratch::new("solo-edit");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = failed(&t, clock.clone(), false);
    clock.store(601, SeqCst);
    until_in(4, || operations(&t).contains("sleep"));
    t.write("test_sample.py", "def test_case(): assert True\n");
    e.reconcile();
    failed_at(&mut e, 2000);
    assert_eq!(operations(&t), "acquire\nsleep\nwake\n");
    fs::remove_file(t.0.join("fail-py-list")).unwrap();
    recovered(&mut e, 3000);
    assert_eq!(operations(&t), "acquire\nsleep\nwake\n");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn request_during_backoff_counts_before_the_next_discovery() {
    before_host(false);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn request_after_admission_counts_before_connect() {
    before_host(true);
}

fn before_host(admitted: bool) {
    let t = Scratch::new("solo-backoff");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = failed(&t, clock.clone(), false);
    if admitted {
        until(|| {
            assert!(pump(&mut e, 1000).is_none());
            e.listing_failure_due() == e.listing_failures() + 2
        });
        assert_eq!(e.control().hosts, 0);
    }
    clock.store(500, SeqCst);
    e.retry_failed();
    clock.store(601, SeqCst);
    // Wait for the idle check before giving the engine its next turn.
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(operations(&t), "acquire\n");
    fs::remove_file(t.0.join("fail-py-list")).unwrap();
    recovered(&mut e, 1000);
    e.shutdown().unwrap();
}

fn during(call: &str) {
    let t = Scratch::new("solo-during");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = failed(&t, clock.clone(), false);
    let hold = hold_retry(&t, &mut e, call);
    clock.store(500, SeqCst);
    e.retry_failed();
    clock.store(601, SeqCst);
    fs::remove_file(hold).unwrap();
    failed_at(&mut e, 2000);
    fs::remove_file(t.0.join("fail-py-list")).unwrap();
    recovered(&mut e, 3000);
    assert_eq!(operations(&t), "acquire\n");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_during_a_returning_listing_is_kept_for_that_inventory() {
    let t = Scratch::new("edit-returning-gap");
    let clock = Arc::new(AtomicI64::new(0));
    // Without the edit this start runs nothing.
    t.write("squeal.config.json",r#"{"pytest":[{"name":"py","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-only"}}"#);
    t.write("test_sample.py", "def test_case(): assert False\n");
    fs::write(t.0.join("fail-py-list"), "").unwrap();
    let mut e = machine(&t, clock);
    failed_at(&mut e, 0);
    let hold = hold_retry(&t, &mut e, "testFiles");
    fs::remove_file(t.0.join("fail-py-list")).unwrap();
    let before = e.control().revision;
    t.write("test_sample.py", "def test_case(): assert True\n");
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 2000).is_none());
        e.control().revision > before
    });
    fs::remove_file(hold).unwrap();
    recovered(&mut e, 2000);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn request_while_discovery_connects_counts_as_activity() {
    during("start");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn request_while_discovery_lists_counts_as_activity() {
    during("testFiles");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn reconnect_of_a_retained_lane_does_not_buy_another_idle_period() {
    let t = Scratch::new("solo-retained");
    let clock = Arc::new(AtomicI64::new(0));
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["a.test.mjs"]}],"baseline":{"onStart":"lookup-only"}}"#);
    script(
        &t.0.join("delay"),
        r#"while IFS= read -r line; do
  case "$line" in *'"testFiles"'*) if [ -f lose ]; then exit 255; fi;; esac
  printf '%s\n' "$line"
done"#,
    );
    let mut e = machine(&t, clock.clone());
    fs::write(t.0.join("lose"), "").unwrap();
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.listing_failure().is_some() && e.control().problem.is_some()
    });
    assert_eq!(e.control().hosts, 1);
    fs::remove_file(t.0.join("lose")).unwrap();
    // Hold off sleep until this retry has admission. Then only the scan
    // itself may keep the clock from expiring during the reconnect.
    let guard = e.remote().unwrap().listing_retry().unwrap();
    clock.store(30_000, SeqCst);
    let discovering = |e: &WorktreeEngine| e.listing_failure_due() == e.listing_failures() + 2;
    until(|| {
        assert!(pump(&mut e, 1000).is_none());
        discovering(&e)
    });
    drop(guard);
    until(|| {
        assert!(pump(&mut e, 1000).is_none());
        !discovering(&e)
    });
    // The guest was lost, not asleep. Its reconnect deadline elapsed,
    // and so did its idle deadline. Sleep before keying the inventory.
    until_in(4, || operations(&t).contains("sleep"));
    assert_eq!(operations(&t), "acquire\nwake\nsleep\n");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_interrupts_a_timed_scan_without_losing_the_machine() {
    let t = Scratch::new("solo-interrupt");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = failed(&t, clock.clone(), false);
    let hold = hold_retry(&t, &mut e, "testFiles");
    let before = e.control().revision;
    clock.store(500, SeqCst);
    t.write("test_sample.py", "def test_case(): assert True\n");
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 2000).is_none());
        e.control().revision > before
    });
    clock.store(601, SeqCst);
    fs::remove_file(t.0.join("fail-py-list")).unwrap();
    fs::remove_file(hold).unwrap();
    recovered(&mut e, 2000);
    assert_eq!(operations(&t), "acquire\n");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn lost_pytest_listing_still_lets_the_machine_sleep() {
    lost_listing(false);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn lost_pytest_listing_beside_node_still_lets_the_machine_sleep() {
    lost_listing(true);
}

fn lost_listing(sibling: bool) {
    let t = Scratch::new("lost-listing");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = if sibling {
        idle(&t, clock.clone())
    } else {
        failed(&t, clock.clone(), false)
    };
    fs::remove_file(t.0.join("fail-py-list")).unwrap();
    fs::write(t.0.join("lose-py-list"), "").unwrap();
    until(|| {
        assert!(pump(&mut e, 2000).is_none());
        fs::read_to_string(t.0.join("calls"))
            .unwrap()
            .contains("lost pytest listing")
            && e.step(2000, 3000).unwrap() > 2010
    });
    clock.store(601, SeqCst);
    until_in(4, || operations(&t).contains("sleep"));
    fs::remove_file(t.0.join("lose-py-list")).unwrap();
    clock.store(180_000, SeqCst);
    until(|| {
        assert!(pump(&mut e, 180_000).is_none());
        assert_eq!(operations(&t), "acquire\nsleep\n");
        e.step(180_000, 181_000).unwrap() > 180_010
    });
    e.retry_failed();
    recovered(&mut e, 180_000);
    assert_eq!(operations(&t), "acquire\nsleep\nwake\n");
    e.shutdown().unwrap();
}
