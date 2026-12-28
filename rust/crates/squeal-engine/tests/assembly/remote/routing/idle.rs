use super::*;
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};

// Move the machine's clock independently of the engine's listing backoff.
fn idle(t: &Scratch, clock: Arc<AtomicI64>) -> WorktreeEngine {
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["a.test.mjs"]}],"pytest":[{"name":"py","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    t.write("test_sample.py", "def test_case(): assert False\n");
    fs::write(t.0.join("fail-py-list"), "").unwrap();
    let mut e = machine(t, clock);
    until(|| pump(&mut e, 0).is_some());
    until(|| {
        pump(&mut e, 0);
        e.control().ready && !e.failed_runners().is_empty()
    });
    e
}

fn machine(t: &Scratch, clock: Arc<AtomicI64>) -> WorktreeEngine {
    machine_with(
        t,
        clock,
        object! {"files"=>array!["a.test.mjs","test_sample.py"],"mixedPython"=>true},
    )
}

fn machine_with(t: &Scratch, clock: Arc<AtomicI64>, peer: Value) -> WorktreeEngine {
    with_pool(t, clock, peer, |_| {})
}

fn with_pool(
    t: &Scratch,
    clock: Arc<AtomicI64>,
    peer: Value,
    configure: impl FnOnce(&mut squeal_json::Object),
) -> WorktreeEngine {
    pooled(t, clock, peer, t.reg(), configure)
}

fn pooled(
    t: &Scratch,
    clock: Arc<AtomicI64>,
    peer: Value,
    reg: Registration,
    configure: impl FnOnce(&mut squeal_json::Object),
) -> WorktreeEngine {
    let provider = t.0.join("provider");
    script(
        &provider,
        // It looks for its orders before it says that it runs: a test may
        // take them away as soon as it reads that.
        r#"held=; if [ "$1" = wake ] && [ -f "$HOME/hold-wake" ]; then held=1; fi
echo "$1" >> "$HOME/operations"
if [ -n "$held" ]; then
  while [ -f "$HOME/hold-wake" ]; do /bin/sleep 0.02; done
  exit 1
fi
if [ "$1" = wake ]; then while [ -f "$HOME/slow-wake" ]; do /bin/sleep 0.02; done; fi
if [ "$1" = wake ] && [ -f "$HOME/fail-wake" ]; then exit 1; fi
if [ "$1" = wake ] && [ -f "$HOME/fail-once" ]; then /bin/mv "$HOME/fail-once" "$HOME/failed"; exit 1; fi
if [ "$1" = acquire ]; then echo '{"v":1,"id":"one","destination":"box","sleepOnIdle":true}'; fi"#,
    );
    let hook = |op: &str| array![provider.to_str().unwrap(), op];
    let mut pool = object! {
        "provider"=>"command", "providerConfig"=>object! {
            "acquire"=>hook("acquire"), "wake"=>hook("wake"), "release"=>hook("release"), "sleep"=>hook("sleep")
        },
        "idleSleepMinutes"=>0.01, "runners"=>"all", "lanes"=>"all", "planning"=>"remote",
        "whenLost"=>"not-run", "environmentMode"=>"remote-key", "diskCheck"=>object!{"enabled"=>false}
    };
    if let Value::Object(options) = &mut pool {
        configure(options);
    }
    let config = t.0.join(".config/squeal");
    fs::create_dir_all(&config).unwrap();
    let settings = object! {
        "repositories"=>object!{t.0.join("repo").to_str().unwrap()=>object!{"stack"=>array!["guests"]}},
        "pools"=>object!{"guests"=>pool}
    };
    fs::write(config.join("pools.json"), to_string(&settings)).unwrap();
    let e = with_peer(t, peer, None, reg, |o| {
        o.now = Arc::new(move || clock.load(SeqCst));
        o.open_exec = Arc::new(|_| Err("no tree".into()));
    });
    e.remote().unwrap().wake();
    e
}

#[path = "idle/whole.rs"]
mod whole;

fn operations(t: &Scratch) -> String {
    fs::read_to_string(t.0.join("operations")).unwrap()
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn listing_retry_does_not_postpone_idle_sleep() {
    let t = Scratch::new("idle-retry");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = idle(&t, clock.clone());
    let attempts = || {
        fs::read_to_string(t.0.join("calls"))
            .unwrap()
            .matches("failed pytest listing")
            .count()
    };
    let before = attempts();
    clock.store(500, SeqCst);
    until(|| {
        pump(&mut e, 2000);
        attempts() > before
    });
    until(|| e.step(2000, 3000).unwrap() > 2010);
    clock.store(601, SeqCst);
    until_in(4, || operations(&t).contains("sleep"));
    assert_eq!(operations(&t), "acquire\nsleep\n");
    e.shutdown().unwrap();
}

fn sleeping_machine(repaired: bool) {
    let t = Scratch::new("asleep-retry");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = idle(&t, clock.clone());
    clock.store(601, SeqCst);
    until_in(4, || operations(&t).contains("sleep"));
    let repair = || fs::remove_file(t.0.join("fail-py-list")).unwrap();
    if repaired {
        repair();
    }
    let mut now = 180_000;
    until(|| {
        assert!(pump(&mut e, now).is_none());
        assert_eq!(operations(&t), "acquire\nsleep\n");
        e.step(now, 1000 + now as i64).unwrap() > now + 10
    });
    e.retry_failed();
    if !repaired {
        until(|| e.step(now, 1000 + now as i64).unwrap() > now + 10);
        assert_eq!(operations(&t), "acquire\nsleep\nwake\n");
        repair();
        now += 40_000;
    }
    let b = result(&mut e, now);
    assert_eq!(b.files[0].file.project, "py");
    assert_eq!(b.files[0].remote.as_deref(), Some("cmd:one"));
    assert_eq!(operations(&t), "acquire\nsleep\nwake\n");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn sleeping_machine_waits_for_a_request_before_retrying() {
    sleeping_machine(true);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn waking_for_a_request_reopens_automatic_retries() {
    sleeping_machine(false);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn idle_deadline_passes_during_a_retry() {
    let t = Scratch::new("busy-retry");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = idle(&t, clock.clone());
    let hold = hold_retry(&t, &mut e, "testFiles");
    clock.store(601, SeqCst);
    // The timer cannot close a lane halfway through the listing. It must
    // sleep once that call finishes, without waiting another idle period.
    let sleep = e.remote().unwrap().sleep_remote().unwrap();
    fs::remove_file(hold).unwrap();
    assert!(matches!(
        sleep,
        squeal_remote::machine_share::SleepOutcome::Busy { .. }
    ));
    until_in(4, || {
        pump(&mut e, 2000);
        operations(&t).contains("sleep")
    });
    assert_eq!(operations(&t), "acquire\nsleep\n");
    e.shutdown().unwrap();
}

fn hold_retry(t: &Scratch, e: &mut WorktreeEngine, call: &str) -> std::path::PathBuf {
    let hold = t.0.join(format!("hold-{call}"));
    fs::write(&hold, "").unwrap();
    until(|| {
        pump(e, 2000);
        fs::read_to_string(t.0.join("calls"))
            .unwrap()
            .contains(&format!("held {call}"))
    });
    hold
}

fn request_during(call: &str) {
    let t = Scratch::new("asked-retry");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = idle(&t, clock.clone());
    let hold = hold_retry(&t, &mut e, call);
    clock.store(500, SeqCst);
    // Both an edit and an explicit run ask for this retry. Neither starts
    // a second attempt, but the request still buys another idle period.
    e.retry_failed();
    clock.store(601, SeqCst);
    fs::remove_file(hold).unwrap();
    until(|| e.step(2000, 3000).unwrap() > 2010);
    fs::remove_file(t.0.join("fail-py-list")).unwrap();
    until_in(4, || {
        let answer = pump(&mut e, 40_000);
        assert_eq!(operations(&t), "acquire\n");
        answer.is_some_and(|b| b.files[0].file.project == "py")
    });
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn request_while_connecting_counts_as_activity() {
    request_during("start");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn request_while_listing_counts_as_activity() {
    request_during("testFiles");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn sleep_and_a_retry_cannot_both_claim_an_idle_machine() {
    use squeal_remote::machine_share::SleepOutcome;
    let t = Scratch::new("racing-retry");
    let e = idle(&t, Arc::default());
    let machine = e.remote().unwrap();
    // The permit is the only barrier before the first lane joins.
    let permit = machine.listing_retry().unwrap();
    assert!(matches!(
        machine.sleep_remote().unwrap(),
        SleepOutcome::Busy { .. }
    ));
    drop(permit);
    assert!(matches!(
        machine.sleep_remote().unwrap(),
        SleepOutcome::Slept { .. }
    ));
    assert!(machine.listing_retry().is_none());
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_pytest_edit_on_the_lane_restored_by_a_retry_counts_as_activity() {
    let t = Scratch::new("restored-pytest");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = idle(&t, clock.clone());
    fs::remove_file(t.0.join("fail-py-list")).unwrap();
    let b = result(&mut e, 2000);
    assert_eq!(b.files[0].file.project, "py");
    assert_eq!(b.files[0].remote.as_deref(), Some("cmd:one"));
    let gate = t.0.join("hold-run-test_sample.py");
    fs::write(&gate, "").unwrap();
    t.write("test_sample.py", "def test_case(): assert True\n");
    e.reconcile();
    until(|| {
        pump(&mut e, 3000);
        fs::read_to_string(t.0.join("calls"))
            .unwrap()
            .contains("open test_sample.py")
    });
    // Only the run ending on this lane can move the deadline. The edit,
    // the sibling's planning and the start of the run were at zero.
    clock.store(500, SeqCst);
    fs::remove_file(gate).unwrap();
    // Stop before node:test also touches the machine to prove the run.
    until(|| {
        assert!(pump(&mut e, 3000).is_none());
        e.control().settling
    });
    clock.store(1099, SeqCst);
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(operations(&t), "acquire\n");
    let edited = result(&mut e, 3000);
    assert_eq!(edited.files[0].file.project, "py");
    assert_eq!(edited.files[0].remote.as_deref(), Some("cmd:one"));
    clock.store(1700, SeqCst);
    until_in(4, || operations(&t).contains("sleep"));
    e.shutdown().unwrap();
}

#[path = "idle/install.rs"]
mod install;

#[path = "idle/edits.rs"]
mod edits;

#[path = "idle/wake.rs"]
mod wake;

#[path = "idle/demand.rs"]
mod demand;

#[path = "idle/boot.rs"]
mod boot;

#[path = "idle/owed.rs"]
mod owed;

#[path = "idle/boundary.rs"]
mod boundary;

#[path = "idle/handover.rs"]
mod handover;
