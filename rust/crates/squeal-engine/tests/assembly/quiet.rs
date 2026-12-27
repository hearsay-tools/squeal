use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn request_requires_a_ready_inventory_even_before_the_next_step() {
    let t = Scratch::new("request-fence");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    result(&mut e, 0);
    let files = [e.status().files[0].file.clone()];
    e.reconcile();
    assert!(!e.status().ready);
    assert!(e.request(&files, 500).is_err());
    e.step(1, 1001).unwrap();
    let (token, Write::Revision(_)) = e.pending().unwrap() else {
        panic!()
    };
    assert!(!e.status().ready);
    assert!(e.request(&files, 500).is_err());
    e.ack(token).unwrap();
    e.shutdown().unwrap();
}

fn assert_quiet(e: &mut WorktreeEngine) {
    assert!(e.quiet().unwrap());
    let c = e.control();
    assert!(c.ready && c.quiet && !c.running && !c.pending);
    assert_eq!((c.hosts, c.files), (0, 1));
    assert!(!e.status().files[0].current);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn quiet_keeps_the_watch_and_history_across_periods_then_rediscovers() {
    let t = Scratch::new("periodic");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    result(&mut e, 0);
    let before = e.status();
    assert_quiet(&mut e);
    #[cfg(target_os = "linux")]
    until(|| !PathBuf::from(format!("/proc/{}", before.hosts[0])).exists());
    for now in [30_000, 60_000, 90_000] {
        let epoch = e.ledger().epoch();
        until(|| {
            e.step(now, 1000).unwrap();
            e.pending().is_some()
        });
        let (token, Write::Revision(stage)) = e.pending().unwrap() else {
            panic!()
        };
        assert_eq!(stage.number(), None);
        assert!(!e.control().ready);
        assert!(!e.quiet().unwrap());
        e.ack(token).unwrap();
        assert!(e.ledger().epoch() > epoch);
        assert!(e.step(now, 1000).unwrap() > now);
        assert_quiet(&mut e);
        assert_eq!(e.status().files[0].known, before.files[0].known);
    }
    e.reconcile();
    assert!(!e.control().ready);
    until(|| {
        assert!(pump(&mut e, 90_001).is_none());
        e.control().ready
    });
    assert_eq!(e.control().hosts, 1);
    assert!(e.status().files[0].current);
    assert_quiet(&mut e);
    t.write("n.mjs", "export default 2;");
    t.write(
        "0-new.test.mjs",
        "import test from 'node:test';test('added',()=>{})",
    );
    let mut now = 90_002;
    until(|| {
        now += 25;
        e.step(now, 1000).unwrap();
        e.pending().is_some()
    });
    assert!(now < 120_000);
    let mut reports = vec![];
    until(|| {
        if let Some(r) = pump(&mut e, now) {
            reports.push(r);
        }
        e.control().files == 2 && e.status().files.iter().all(|f| f.current)
    });
    // The later path sorts first by name, but last by stable inventory id.
    let files = e.status().files;
    assert!(files.iter().map(|f| f.file.clone()).eq(e.inventory_files()));
    assert_eq!(files[0].file.path, "a.test.mjs");
    assert_eq!(files[1].file.path, "0-new.test.mjs");
    let changed = reports
        .iter()
        .flat_map(|r| &r.files)
        .find(|f| f.file.path == "a.test.mjs")
        .unwrap();
    assert_eq!(changed.states[0].outcome, Outcome::Fail);
    assert_ne!(changed.key, before.files[0].key);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn neither_a_flight_nor_its_result_can_be_parked() {
    let t = Scratch::new("barrier");
    let mut e = block(&t, Seed::default());
    let tier = e.active_tier().unwrap().id;
    assert!(!e.quiet().unwrap());
    assert!(e.control().executing);
    fs::write(t.0.join("tmp/done"), "").unwrap();
    until(|| {
        e.step(0, 1000).unwrap();
        let Some((token, w)) = e.pending() else {
            return false;
        };
        let results = matches!(w, Write::Results(_));
        assert!(!e.control().ready && !e.status().ready && e.control().pending);
        assert!(!e.quiet().unwrap());
        assert_eq!(e.active_tier().unwrap().id, tier);
        assert_eq!(e.pending().unwrap().0, token);
        if results {
            assert!(!e.control().executing);
            let files = [e.status().files[0].file.clone()];
            assert!(e.request(&files, 500).is_err());
        }
        e.ack(token).unwrap();
        results
    });
    assert_quiet(&mut e);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn requested_lookup_miss_survives_held_quiet_and_synthetic_admission() {
    let t = Scratch::new("lookup");
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}"#,
    );
    t.write("a.test.mjs", r#"import test from 'node:test';import fs from 'node:fs';test('once',()=>fs.appendFileSync(process.env.TMPDIR+'/calls','1'))"#);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.control().ready
    });
    let f = e.status().files.pop().unwrap();
    assert_eq!(f.phase, None);
    assert_quiet(&mut e);
    e.hold_until(Some(100));
    e.request(&[f.file], 500).unwrap();
    assert!(!e.control().ready);
    until(|| {
        assert!(pump(&mut e, 1).is_none());
        e.control().ready
    });
    assert_eq!(e.control().hosts, 1);
    assert_eq!(e.status().files[0].phase, Some(Phase::Queued));
    assert_quiet(&mut e);
    until(|| e.step(99, 1099).unwrap() == 100);
    let denied = |_| panic!("external grant before discovery");
    let wake = e.step_with(100, 1100, denied, |_| {}).unwrap();
    assert_eq!(wake, 100);
    assert!(e.active_tier().is_none());
    assert!(!e.control().ready);
    assert_eq!(e.status().files[0].phase, Some(Phase::Queued));
    let mut fresh = false;
    until(|| {
        e.step_with(
            100,
            1100,
            |ask| {
                assert!(fresh);
                Some(squeal_scheduler::Grant::local(ask.want))
            },
            |_| {},
        )
        .unwrap();
        if let Some((id, w)) = e.pending() {
            let inventory = matches!(w, Write::Inventory(_));
            e.ack(id).unwrap();
            if inventory {
                fresh = true;
                assert!(
                    !e.quiet().unwrap(),
                    "do not close between wake and dispatch"
                );
            }
        }
        e.active_tier().is_some()
    });
    assert!(fresh);
    let r = result(&mut e, 100);
    assert_eq!(r.files[0].decision, Decision::Accepted);
    assert_eq!(r.files[0].key, f.key);
    assert!(e.step(101, 1101).unwrap() > 101);
    assert!(!e.control().running);
    assert_eq!(fs::read_to_string(t.0.join("tmp/calls")).unwrap(), "1");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn ignored_install_change_wakes_even_without_a_revision() {
    let t = Scratch::new("patch");
    t.write(".gitignore", "node_modules/\npatches/\n");
    for dir in ["patches", "node_modules"] {
        fs::create_dir(t.0.join("repo").join(dir)).unwrap();
    }
    t.write(
        "node_modules/.package-lock.json",
        r#"{"lockfileVersion":3,"packages":{}}"#,
    );
    t.write("patches/a.patch", "old");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let first = result(&mut e, 0);
    assert_quiet(&mut e);
    t.write("patches/a.patch", "new");
    let next = result(&mut e, 30_000);
    assert_eq!(next.revision, first.revision);
    assert_ne!(next.files[0].key, first.files[0].key);
    assert_eq!(next.files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

/// Git shows no change after either of these, but a runner that starts could
/// find one. The ordinary pass opens the hosts for such an event, and a
/// comparison takes it out of the watch (032-1018).
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_comparison_beside_closed_hosts_keeps_an_event_without_a_change() {
    let t = Scratch::new("event");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    result(&mut e, 0);
    assert_quiet(&mut e);
    assert!(e.confirm_inputs(1000).unwrap());
    assert_quiet(&mut e);
    t.write("gone.txt", "");
    fs::remove_file(t.0.join("repo/gone.txt")).unwrap();
    // macOS tells of it some milliseconds later.
    #[cfg(target_os = "macos")]
    until(|| !e.confirm_inputs(1000).unwrap());
    #[cfg(not(target_os = "macos"))]
    assert!(!e.confirm_inputs(1000).unwrap());
    until(|| {
        pump(&mut e, 0);
        e.control().ready && e.control().hosts == 1
    });
    assert!(e.status().files[0].current);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn dead_host_is_loss_not_quiet() {
    let t = Scratch::new("lost");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    result(&mut e, 0);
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
    until(|| !e.control().ready);
    assert!(!e.quiet().unwrap());
    assert!(!e.status().files[0].current);
    assert_eq!(e.step(1, 1001).unwrap(), 1001);
    assert!(e.control().problem.is_some());
    until(|| {
        assert!(pump(&mut e, 1001).is_none());
        e.control().ready
    });
    assert!(e.control().last_loss.is_some());
    assert!(e.status().files[0].current);
    assert_quiet(&mut e);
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
    assert!(e.quiet().unwrap());
    until(|| e.step(50, 1_050).unwrap() == 51);
    assert!(e.control().quiet);
    assert!(!e.status().running);
    // Slow-group work needs a grant, but not during the eligibility probe.
    e.step_with(51, 1051, |_| panic!("offered while quiet"), |_| {})
        .unwrap();
    assert!(!e.control().ready);
    until(|| {
        assert!(pump(&mut e, 51).is_none());
        e.control().ready
    });
    let mut offers = 0;
    e.step_with(
        51,
        1051,
        |ask| {
            offers += 1;
            Some(squeal_scheduler::Grant::local(ask.want))
        },
        |_| {},
    )
    .unwrap();
    assert_eq!(offers, 1);
    assert!(e.control().executing);
    assert_eq!(result(&mut e, 51).files[0].states[0].outcome, Outcome::Fail);
    e.shutdown().unwrap();
}
