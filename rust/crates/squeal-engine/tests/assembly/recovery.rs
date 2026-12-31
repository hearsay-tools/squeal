use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn learns_runtime_growth_then_restores_acknowledged_evidence() {
    let t = Scratch::new("runtime");
    t.write("a.test.mjs",r#"import test from 'node:test'; test('dynamic',async()=>{const name='n';await import('./'+name+'.mjs')});"#);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut observed = None;
    until(|| {
        e.step(0, 1000).unwrap();
        if let Some((id, w)) = e.pending() {
            if let Write::Results(r) = w {
                assert_eq!(r.files[0].decision, Decision::Accepted);
                observed = e.learned().cloned();
            }
            e.ack(id).unwrap();
        }
        observed.is_some()
    });
    let file = e.status().files.pop().unwrap();
    let ledger = e.ledger();
    let seed = Seed {
        revision: 42,
        exact: None,
        rows: ledger
            .present()
            .map(|id| {
                (
                    ledger.paths().require(id).unwrap().to_vec(),
                    ledger.record(id).unwrap().clone(),
                )
            })
            .collect(),
        known: vec![(file.file, file.known.unwrap())],
        observed,
        globs: vec![],
    };
    e.shutdown().unwrap();
    let mut e = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.status().ready
    });
    assert_eq!(e.status().revision, 42);
    assert!(e.status().files[0].current, "{:?}", e.status());
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn deadline_and_idle_bound_fire_without_an_edit() {
    let t = Scratch::new("clock");
    let mut e = block(&t, Seed::default());
    let batch = result(&mut e, 600_001);
    assert_eq!(batch.end, End::TimedOut);
    assert!(!e.status().files[0].current);
    e.set_idle(true);
    until(|| {
        pump(&mut e, 4_200_001);
        e.status().idle_due
    });
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn host_death_is_visible_and_cannot_settle_selected_work() {
    let t = Scratch::new("lost");
    let mut e = block(&t, Seed::default());
    let pid = e.status().hosts[0];
    assert!(pid > 1);
    assert!(
        Command::new("/bin/kill")
            .env_clear()
            .args(["-KILL", &pid.to_string()])
            .status()
            .unwrap()
            .success()
    );
    fs::write(t.0.join("tmp/done"), "").unwrap();
    until(|| {
        pump(&mut e, 0);
        e.status().last_loss.is_some()
    });
    assert!(!e.status().ready);
    // Host loss must yield a batch even if no replacement can be started.
    t.write("squeal.config.json", "not JSON");
    let mut batch = None;
    until(|| {
        batch = pump(&mut e, 1_001);
        assert!(
            !e.status()
                .problem
                .is_some_and(|s| s.contains("squeal.config.json"))
        );
        batch.is_some()
    });
    let batch = batch.unwrap();
    assert_eq!(batch.end, End::Lost);
    assert_ne!(batch.files[0].decision, Decision::Accepted);
    assert_ne!(e.status().files[0].phase, Some(Phase::Settled));
    assert!(e.status().last_loss.is_some());
    e.shutdown().unwrap();
}

/// The pause takes the request in. No later listing has to ask for it again.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_look_asked_for_in_the_pause_after_a_loss_is_not_owed_for_ever() {
    let t = Scratch::new("pause");
    let test = |n: u8| format!("import test from 'node:test'; test('a{n}',()=>{{}});");
    t.write("a.test.mjs", &test(1));
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let at = Instant::now();
    let drive = |e: &mut WorktreeEngine, done: fn(&WorktreeEngine) -> bool| {
        until(|| {
            pump(e, at.elapsed().as_millis() as u64);
            done(e)
        });
    };
    let settled = |e: &WorktreeEngine| {
        let s = e.status();
        s.ready && s.files.iter().all(|f| f.current)
    };
    drive(&mut e, settled);
    // First nothing is left to run after the pause, then the edited file.
    for edit in [false, true] {
        let pid = e.status().hosts[0].to_string();
        let kill = Command::new("/bin/kill").args(["-KILL", &pid]).status();
        assert!(kill.unwrap().success());
        if edit {
            t.write("a.test.mjs", &test(2));
        } else {
            e.reconcile();
        }
        drive(&mut e, |e| e.control().problem.is_some());
        e.reconcile();
        drive(&mut e, settled);
    }
    e.shutdown().unwrap();
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn unrepresentable_name_retires_host_not_the_raw_revision() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let t = Scratch::new("bytes");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    result(&mut e, 0);
    let pid = e.status().hosts[0];
    let name = b"extra-\xff";
    fs::write(t.0.join("repo").join(OsStr::from_bytes(name)), "raw").unwrap();
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        e.status().ready
    });
    assert!(e.status().revision > 0);
    assert!(e.ledger().paths().lookup(name).is_some());
    assert_ne!(pid, e.status().hosts[0]);
    assert!(e.status().last_loss.is_some());
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn foreign_or_delisted_seed_is_not_a_hit() {
    let t = Scratch::new("missing");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    result(&mut e, 0);
    let file = e.status().files.pop().unwrap();
    let known = (file.file, file.known.unwrap());
    e.shutdown().unwrap();
    let other = Scratch::new("other");
    assert!(
        WorktreeEngine::start(
            other.reg(),
            Seed {
                known: vec![known.clone()],
                ..Default::default()
            },
            0
        )
        .is_err()
    );
    let path = t.0.join("repo/a.test.mjs");
    let bytes = fs::read(&path).unwrap();
    fs::remove_file(&path).unwrap();
    let mut e = WorktreeEngine::start(
        t.reg(),
        Seed {
            known: vec![known],
            ..Default::default()
        },
        0,
    )
    .unwrap();
    until(|| {
        pump(&mut e, 0);
        e.status().ready
    });
    assert!(e.status().files.is_empty());
    fs::write(&path, bytes).unwrap();
    e.reconcile();
    until(|| {
        pump(&mut e, 0);
        e.status().ready
    });
    assert!(e.status().files[0].known.is_none());
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn deadline_cancels_even_while_revision_writer_is_paused() {
    let t = Scratch::new("writer");
    let mut e = block(&t, Seed::default());
    e.reconcile();
    e.step(1, 1001).unwrap();
    let (token, Write::Revision(_)) = e.pending().unwrap() else {
        panic!()
    };
    e.step(600_001, 601_001).unwrap();
    assert_eq!(e.pending().unwrap().0, token);
    // Let the runner return a cancellation, but do not release the writer yet.
    until(|| {
        e.step(600_001, 601_001).unwrap();
        assert_eq!(e.pending().unwrap().0, token);
        !e.status().executing
    });
    e.ack(token).unwrap();
    assert_eq!(result(&mut e, 600_001).end, End::TimedOut);
    assert!(!e.status().files[0].current);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn private_log_tree_lasts_until_ack_and_is_not_reused_after_restart() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let t = Scratch::new("private");
    let temp = t.0.join("tmp");
    let sentinel = temp.join("other-data");
    fs::write(&sentinel, "keep").unwrap();
    let mut previous = None;
    for _ in 0..2 {
        let mut reg = t.reg();
        reg.incarnation = "../outside".to_owned();
        let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
        until(|| {
            e.step(0, 1000).unwrap();
            if let Some((id, write)) = e.pending() {
                if matches!(write, Write::Results(_)) {
                    return true;
                }
                e.ack(id).unwrap();
            }
            false
        });
        let logs = fs::read_dir(&temp)
            .unwrap()
            .map(|p| p.unwrap().path())
            .find(|p| p.is_dir())
            .unwrap();
        assert_ne!(previous.as_ref(), Some(&logs));
        assert_eq!(logs.metadata().unwrap().permissions().mode() & 0o777, 0o700);
        assert!(!t.0.join("outside-1").exists());
        let report = logs.join("node-test/app/run.json");
        assert!(report.is_file());
        symlink(&temp, logs.join("link")).unwrap();
        let token = e.pending().unwrap().0;
        assert!(e.ack(token + 1).is_err());
        e.step(1, 1001).unwrap();
        assert!(report.is_file());
        e.ack(token).unwrap();
        assert!(!logs.exists());
        assert!(e.status().last_loss.is_none());
        assert_eq!(fs::read_to_string(&sentinel).unwrap(), "keep");
        previous = Some(logs);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn quiet_request_rechecks_settled_inputs_before_watch_debounce() {
    let t = Scratch::new("request-wake");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let first = result(&mut e, 0);
    assert!(e.quiet().unwrap());
    t.write("n.mjs", "export default 3;");
    e.request(std::slice::from_ref(&first.files[0].file), 100)
        .unwrap();
    assert!(!e.control().ready);
    assert!(!e.status().files[0].current);
    let next = result(&mut e, 0);
    assert_ne!(next.files[0].key, first.files[0].key);
    assert_eq!(next.files[0].decision, Decision::Accepted);
    assert_eq!(next.files[0].states[0].outcome, Outcome::Fail);
    e.shutdown().unwrap();
}
