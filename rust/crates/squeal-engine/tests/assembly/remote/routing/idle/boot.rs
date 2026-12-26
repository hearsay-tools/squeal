//! 032-752: the machine wakes, but takes no connection yet, or the wake
//! outlasts the scan that asked for it. The request is still open.
use super::*;

fn asleep(t: &Scratch, clock: &AtomicI64, times: usize) {
    clock.fetch_add(601, SeqCst);
    until_in(4, || operations(t).matches("sleep").count() == times);
}

pub(super) fn configured(t: &Scratch, runners: &str) {
    let node = object! {"name"=>"app","include"=>array!["a.test.mjs"]};
    let py = object! {"name"=>"py","include"=>array!["test_sample.py"]};
    let baseline = object! {"onStart"=>"lookup-only"};
    let settings = match runners {
        "node" => object! {"nodeTest"=>array![node],"baseline"=>baseline},
        "pytest" => object! {"pytest"=>array![py],"baseline"=>baseline},
        _ => object! {"nodeTest"=>array![node],"pytest"=>array![py],"baseline"=>baseline},
    };
    t.write("test_sample.py", "def test_case(): assert False\n");
    t.write("squeal.config.json", &to_string(&settings));
}

pub(super) fn edit(t: &Scratch, runners: &str, n: usize) {
    if runners == "node" {
        t.write("a.test.mjs", &format!("export default {n};"));
    } else {
        t.write("test_sample.py", &format!("def test_case(): assert {n}\n"));
    }
}

/// The machine wakes for an edit and refuses the connection.
fn booting(t: &Scratch, clock: &Arc<AtomicI64>, runners: &str, gate: &str) -> WorktreeEngine {
    configured(t, runners);
    let mut e = machine(t, clock.clone());
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.control().ready
    });
    asleep(t, clock, 1);
    fs::write(t.0.join(gate), "").unwrap();
    edit(t, runners, 2);
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 1000).is_none());
        operations(t).contains("wake") && e.control().problem.is_some()
    });
    e
}

pub(super) fn ran_once(e: &mut WorktreeEngine, now: u64) {
    let mut ran = vec![];
    until(|| {
        if let Some(b) = pump(e, now) {
            for file in b.files {
                assert_eq!(file.remote.as_deref(), Some("cmd:one"));
                ran.push(file.file.path);
            }
        }
        !ran.is_empty() && e.control().ready && e.unfinished().next().is_none()
    });
    assert_eq!(ran.len(), 1, "{ran:?}");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_survives_a_machine_that_sleeps_again_before_it_takes_a_connection() {
    for runners in ["node", "pytest", "both"] {
        let t = Scratch::new("boot-sleep");
        let clock = Arc::new(AtomicI64::new(0));
        let mut e = booting(&t, &clock, runners, "fail-pass");
        asleep(&t, &clock, 2);
        fs::remove_file(t.0.join("fail-pass")).unwrap();
        clock.fetch_add(30_000, SeqCst);
        // Nobody asks again.
        ran_once(&mut e, 32_000);
        assert!(operations(&t).ends_with("sleep\nwake\n"), "{runners}");
        assert!(!e.remote().unwrap().wake_failed());
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_request_while_the_machine_starts_does_not_wait_for_the_lane() {
    let t = Scratch::new("boot-ask");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = booting(&t, &clock, "node", "fail-pass");
    fs::remove_file(t.0.join("fail-pass")).unwrap();
    e.retry_failed();
    e.reconcile();
    ran_once(&mut e, 2500);
    assert_eq!(operations(&t).matches("sleep").count(), 1);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_second_edit_survives_a_wake_that_outlasts_its_scan() {
    for runners in ["node", "pytest", "both"] {
        let t = Scratch::new("long-wake");
        let clock = Arc::new(AtomicI64::new(0));
        configured(&t, runners);
        let mut reg = t.reg();
        reg.call_timeout = Duration::from_secs(2);
        let peer = object! {"files"=>array!["a.test.mjs","test_sample.py"],"mixedPython"=>true};
        let mut e = pooled(&t, clock.clone(), peer, reg, |_| {});
        until(|| {
            assert!(pump(&mut e, 0).is_none());
            e.control().ready
        });
        asleep(&t, &clock, 1);
        let hold = t.0.join("hold-wake");
        fs::write(&hold, "").unwrap();
        edit(&t, runners, 2);
        e.reconcile();
        until(|| {
            assert!(pump(&mut e, 1000).is_none());
            operations(&t).contains("wake")
        });
        edit(&t, runners, 3);
        e.reconcile();
        until(|| {
            assert!(pump(&mut e, 1500).is_none());
            e.control().problem.is_some_and(|p| p.contains("timed out"))
        });
        assert!(!e.remote().unwrap().wake_failed(), "the wake still runs");
        fs::remove_file(hold).unwrap();
        until(|| e.remote().unwrap().wake_failed());
        clock.fetch_add(31_000, SeqCst);
        ran_once(&mut e, 60_000);
        assert_eq!(operations(&t), "acquire\nsleep\nwake\nwake\n", "{runners}");
        e.shutdown().unwrap();
    }
}

/// A command wakes the machine. No lane asked, so nothing is owed.
fn command(beside: bool, fails: bool) {
    let t = Scratch::new("command-wake");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = if beside {
        idle(&t, clock.clone())
    } else {
        whole::failed(&t, clock.clone(), false)
    };
    asleep(&t, &clock, 1);
    let gate = t.0.join("fail-wake");
    if fails {
        fs::write(&gate, "").unwrap();
    }
    e.remote().unwrap().exec_begin("token").unwrap();
    until(|| operations(&t).contains("wake"));
    e.remote().unwrap().exec_end("token");
    if fails {
        fs::remove_file(gate).unwrap();
    } else {
        asleep(&t, &clock, 2);
    }
    let before = operations(&t);
    fs::remove_file(t.0.join("fail-py-list")).unwrap();
    for now in [180_000, 240_000] {
        clock.fetch_add(60_000, SeqCst);
        until(|| {
            assert!(pump(&mut e, now).is_none());
            assert_eq!(operations(&t), before);
            e.step(now, 1000 + now as i64).unwrap() > now + 10
        });
    }
    assert!(!e.remote().unwrap().wake_failed());
    e.retry_failed();
    assert_eq!(e.remote().unwrap().wake_retry_in(), None);
    whole::recovered(&mut e, 240_000);
    assert_eq!(operations(&t), format!("{before}wake\n"));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_command_that_woke_the_machine_leaves_no_request() {
    command(false, false);
    command(true, false);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_command_that_failed_to_wake_the_machine_leaves_no_request() {
    command(false, true);
    command(true, true);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_machine_that_refuses_after_the_wake_may_sleep() {
    let t = Scratch::new("boot-refused");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = booting(&t, &clock, "node", "refuse-pass");
    let failures = e.listing_failures();
    // A timed scan inside the idle period does not extend it.
    clock.fetch_add(500, SeqCst);
    until(|| {
        assert!(pump(&mut e, 5000).is_none());
        e.listing_failures() > failures
    });
    clock.fetch_add(101, SeqCst);
    until_in(4, || operations(&t).matches("sleep").count() == 2);
    e.shutdown().unwrap();
}

/// A command wakes the machine, which then takes no connection. The next
/// scan is the install watch's own, or it answers an edit.
fn scan_after_command(asked: bool) {
    let t = Scratch::new("command-scan");
    let clock = Arc::new(AtomicI64::new(0));
    configured(&t, "pytest");
    let mut e = machine(&t, clock.clone());
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.control().ready
    });
    asleep(&t, &clock, 1);
    let begin = e.remote().unwrap().exec_begin("token").unwrap();
    assert!(begin.json().to_string().contains("no tree"));
    fs::write(t.0.join("fail-pass"), "").unwrap();
    if asked {
        edit(&t, "pytest", 2);
        e.reconcile();
    } else {
        fs::write(t.0.join("py-hash"), "different").unwrap();
    }
    until(|| {
        assert!(pump(&mut e, 30_000).is_none());
        e.control().problem.is_some()
    });
    assert_eq!(e.remote().unwrap().wake_failed(), asked);
    asleep(&t, &clock, 2);
    fs::remove_file(t.0.join("fail-pass")).unwrap();
    clock.fetch_add(31_000, SeqCst);
    if asked {
        ran_once(&mut e, 62_000);
    } else {
        let before = operations(&t);
        until(|| {
            assert!(pump(&mut e, 62_000).is_none());
            assert_eq!(operations(&t), before);
            e.step(62_000, 63_000).unwrap() > 62_010
        });
    }
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_scan_that_nobody_asked_for_leaves_no_request_after_a_command() {
    scan_after_command(false);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_after_a_command_survives_a_machine_that_takes_no_connection_yet() {
    scan_after_command(true);
}
