use super::*;

fn delayed(t: &Scratch, op: &str) -> WorktreeEngine {
    let mut reg = fixture(t);
    reg.close_timeout = Duration::from_millis(100);
    allow(t, true);
    fs::write(t.0.join(format!("delay-{op}")), "").unwrap();
    WorktreeEngine::start(reg, Seed::default(), 0).unwrap()
}
#[test]
fn quiet_retires_off_owner() {
    let t = Scratch::new("quiet");
    let mut e = delayed(&t, "rm");
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    let start = Instant::now();
    assert!(e.quiet().unwrap());
    assert!(
        start.elapsed() < Duration::from_millis(100),
        "{:?}",
        start.elapsed()
    );
    until(|| {
        pump(&mut e, 0);
        !t.0.join("live").exists()
    });
    e.shutdown().unwrap();
}
#[test]
fn shutdown_stops_discovery() {
    let t = Scratch::new("stop");
    let mut e = delayed(&t, "version");
    until(|| {
        pump(&mut e, 0);
        t.0.join("entered").exists()
    });
    let start = Instant::now();
    e.shutdown().unwrap();
    let calls = fs::read_to_string(t.0.join("calls")).unwrap();
    assert!(
        start.elapsed() < Duration::from_millis(200),
        "{:?} {calls}",
        start.elapsed()
    );
    assert_eq!(calls, "version\n");
    assert!(!t.0.join("live").exists());
    let pid = fs::read_to_string(t.0.join("entered")).unwrap();
    assert!(
        !Command::new("/bin/sh")
            .args(["-c", "kill -0 \"$1\" 2>/dev/null", "sh", pid.trim()])
            .status()
            .unwrap()
            .success()
    );
}

fn producer_change(revoke: bool, quiet: bool) {
    let t = Scratch::new("confirm");
    let reg = fixture(&t);
    allow(&t, true);
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    let pass = result(&mut e, 0);
    assert!(e.confirm_inputs(1233).unwrap());
    if quiet {
        assert!(e.quiet().unwrap());
    }
    if revoke {
        allow(&t, false);
    } else {
        fs::write(t.0.join("rebuilt"), "").unwrap();
    }
    if quiet {
        let next = result(&mut e, 30_000);
        assert_eq!(next.revision, pass.revision);
        assert_ne!(next.files[0].key, pass.files[0].key);
    } else {
        assert!(!e.confirm_inputs(1234).unwrap());
        assert!(e.pending_pass_changed());
        assert!(!e.status().files[0].current);
        let (token, Write::Revision(stage)) = e.pending().unwrap() else {
            panic!()
        };
        assert_eq!(stage.number(), None);
        e.ack(token).unwrap();
        assert!(!e.status().files[0].current);
    }
    e.shutdown().unwrap();
    assert!(!t.0.join("live").exists());
}
#[test]
fn producer_revocation_alone() {
    producer_change(true, false);
}
#[test]
fn producer_image_changed() {
    producer_change(false, false);
}
#[test]
fn producer_quiet_image_wake() {
    producer_change(false, true);
}

#[test]
fn producer_comparison_obeys_original_deadline() {
    let t = Scratch::new("slow-inspect");
    let reg = fixture(&t);
    allow(&t, true);
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    result(&mut e, 0);
    fs::write(t.0.join("delay-image"), "").unwrap();
    let start = Instant::now();
    let end = start + Duration::from_millis(100);
    assert_eq!(e.poll_confirm_inputs(1234, end).unwrap(), None);
    until(|| t.0.join("entered").exists());
    until(|| match e.poll_confirm_inputs(1234, end) {
        Ok(None) => false,
        Err(e) if e.kind() == std::io::ErrorKind::TimedOut => true,
        other => panic!("expected timeout, got {other:?}"),
    });
    assert!(start.elapsed() < Duration::from_millis(300));
    assert!(e.status().files[0].current);
    assert!(e.control().last_loss.is_none());
    assert!(t.0.join("live").exists());
    fs::remove_file(t.0.join("delay-image")).unwrap();
    assert!(e.confirm_inputs(1235).unwrap());
    fs::write(t.0.join("rebuilt"), "").unwrap();
    assert!(!e.confirm_inputs(1236).unwrap());
    assert!(!e.status().files[0].current);
    e.shutdown().unwrap();
    assert!(!t.0.join("live").exists());
}

fn poll_after_expiry(e: &mut WorktreeEngine) {
    let end = Instant::now() + Duration::from_millis(500);
    assert_eq!(e.poll_confirm_inputs(1234, end).unwrap(), None);
    // Let the worker reply, but keep the owner off the channel until expiry.
    std::thread::sleep(end.saturating_duration_since(Instant::now()));
    assert_eq!(
        e.poll_confirm_inputs(1234, end).unwrap_err().kind(),
        std::io::ErrorKind::TimedOut
    );
}

#[test]
fn expired_owner_keeps_healthy_host() {
    let t = Scratch::new("queued-current");
    let reg = fixture(&t);
    allow(&t, true);
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    result(&mut e, 0);
    poll_after_expiry(&mut e);
    assert!(e.status().files[0].current);
    assert!(e.control().last_loss.is_none());
    assert!(t.0.join("live").exists());
    e.shutdown().unwrap();
}

fn delayed_poll(revoke: bool) {
    let t = Scratch::new("queued-refusal");
    let reg = fixture(&t);
    allow(&t, true);
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    result(&mut e, 0);
    assert!(e.status().files[0].current);
    if revoke {
        allow(&t, false);
    } else {
        fs::write(t.0.join("rebuilt"), "").unwrap();
    }
    poll_after_expiry(&mut e);
    assert!(!e.status().files[0].current);
    e.step(1, 1235).unwrap();
    assert!(e.pending_pass_changed());
    if revoke {
        assert!(e.control().last_loss.unwrap().contains("allow-container"));
    } else {
        assert!(e.control().last_loss.is_none());
    }
    e.shutdown().unwrap();
}

#[test]
fn expired_owner_keeps_queued_image_mismatch() {
    delayed_poll(false);
}

#[test]
fn expired_owner_keeps_queued_revocation() {
    delayed_poll(true);
}

#[test]
fn shutdown_retains_cleanup_past_deadline() {
    let t = Scratch::new("retiring");
    let mut e = delayed(&t, "rm");
    result(&mut e, 0);
    assert!(e.quiet().unwrap());
    let start = Instant::now();
    assert_eq!(
        e.shutdown().unwrap_err().kind(),
        std::io::ErrorKind::TimedOut
    );
    assert!(start.elapsed() < Duration::from_millis(300));
    until(|| !t.0.join("live").exists() && fs::read_dir(t.0.join("tmp")).unwrap().next().is_none());
}

fn cancel_launch(mode: &str) {
    let t = Scratch::new("cancel-launch");
    let mut reg = fixture(&t);
    reg.close_timeout = if mode == "delay-rm" {
        Duration::from_millis(100)
    } else {
        Duration::from_secs(2)
    };
    allow(&t, true);
    fs::write(t.0.join("delay-run"), "").unwrap();
    fs::write(t.0.join(mode), "").unwrap();
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        t.0.join("entered").exists()
    });
    assert!(t.0.join("live").exists());
    let start = Instant::now();
    let result = e.shutdown();
    match mode {
        "fail-rm" => {
            let error = result.unwrap_err().to_string();
            assert!(
                error.contains("docker rm") && error.contains("busy"),
                "{error}"
            );
            assert!(t.0.join("live").exists());
        }
        "delay-rm" => {
            assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::TimedOut);
            assert!(start.elapsed() < Duration::from_millis(500));
            until(|| {
                !t.0.join("live").exists()
                    && fs::read_dir(t.0.join("tmp")).unwrap().next().is_none()
            });
        }
        _ => {
            result.unwrap();
            assert!(!t.0.join("live").exists());
        }
    }
    let calls = fs::read_to_string(t.0.join("calls")).unwrap();
    assert!(
        calls.starts_with("version\nimage\nps\nrun\nps\nps\nrm\n"),
        "{calls}"
    );
    assert!(!calls.contains("exec"));
}
#[test]
fn cancelled_launch_removed() {
    cancel_launch("success");
}
#[test]
fn cancelled_launch_reports_failed_removal() {
    cancel_launch("fail-rm");
}
#[test]
fn cancelled_launch_outlives_shutdown_budget() {
    cancel_launch("delay-rm");
}

fn mounted_install(quiet: bool) {
    let t = Scratch::new("mounted-install");
    let reg = fixture(&t);
    allow(&t, true);
    let path = crate::python::site(&t).join("extra.pth");
    t.write(
        "test_sample.py",
        "import os\ndef test_sample(): assert not os.getenv('PTH_R2')\n",
    );
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    let pass = result(&mut e, 0);
    assert_eq!(pass.files[0].states[0].outcome, Outcome::Pass);
    assert!(e.confirm_inputs(1233).unwrap());
    let old = e.status_view().withdrawals();
    let launches = || {
        fs::read_to_string(t.0.join("calls"))
            .unwrap()
            .lines()
            .filter(|s| *s == "run")
            .count()
    };
    let count = launches();
    if quiet {
        assert!(e.quiet().unwrap());
    }
    let change = || fs::write(&path, "import os; os.environ['PTH_R2']='1'\n").unwrap();
    change();
    if quiet {
        until(|| {
            e.step(30_000, 31_000).unwrap();
            e.pending().is_some()
        });
    } else {
        assert!(!e.confirm_inputs(1234).unwrap());
    }
    assert_eq!(count, launches());
    assert!(e.pending_pass_changed());
    assert!(!e.status().files[0].current);
    let (token, Write::Revision(stage)) = e.pending().unwrap() else {
        panic!()
    };
    assert_eq!(stage.number(), None);
    fs::remove_file(&path).unwrap();
    e.ack(token).unwrap();
    assert!(e.status_view().withdrawals() > old);
    assert!(!e.status().files[0].current);
    change();
    let fail = result(&mut e, 30_000);
    assert_ne!(fail.files[0].key, pass.files[0].key);
    assert_eq!(fail.files[0].decision, Decision::Accepted, "{fail:?}");
    assert!(
        fail.files[0]
            .states
            .iter()
            .any(|s| s.outcome == Outcome::Fail)
    );
    e.shutdown().unwrap();
}
#[test]
fn mounted_install_confirmation() {
    mounted_install(false);
}
#[test]
fn mounted_install_quiet_wake() {
    mounted_install(true);
}

#[path = "retirement.rs"]
mod retirement;
