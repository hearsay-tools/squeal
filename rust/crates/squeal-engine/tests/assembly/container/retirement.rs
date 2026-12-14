use super::*;

#[test]
fn acknowledged_logs_retire_until_reap() {
    retire_logs(false);
}
#[test]
fn acknowledged_logs_retire_until_shutdown() {
    retire_logs(true);
}
fn retire_logs(shutdown: bool) {
    let t = Scratch::new("log-retirement");
    let reg = fixture(&t);
    allow(&t, true);
    for flag in ["block", "delay-rm"] {
        fs::write(t.0.join(flag), "").unwrap();
    }
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        t.0.join("tmp/started").exists()
    });
    fs::rename(t.0.join("repo/.git"), t.0.join("missing")).unwrap();
    e.reconcile();
    until(|| {
        e.step(1, 2000).unwrap();
        e.control().last_loss.is_some()
    });
    e.step(2, 3000).unwrap();
    let (token, Write::Results(batch)) = e.pending().unwrap() else {
        panic!("expected loss")
    };
    assert_eq!(batch.end, End::Lost);
    let public = e.pending_run().unwrap().log_dir.to_owned();
    fs::write(public.join("retained"), "").unwrap();
    until(|| {
        fs::read_to_string(t.0.join("calls"))
            .unwrap()
            .ends_with("rm\n")
    });
    e.ack(token).unwrap();
    assert!(!public.exists());
    assert!(t.0.join("live").exists());
    let private = fs::read_dir(t.0.join("tmp"))
        .unwrap()
        .map(|p| p.unwrap().path())
        .find(|p| p.join("retained").exists())
        .unwrap();
    if !shutdown {
        until(|| {
            e.step(3, 4000).unwrap();
            !private.exists()
        });
    }
    e.shutdown().unwrap();
    assert!(!t.0.join("live").exists());
    assert!(!private.exists() && !public.exists());
}
