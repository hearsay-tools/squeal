use super::*;

// 032-1160: a browser group creates a runtime file on the guest. The
// worktree has none, including when a later pass reads the same file.
fn browser(read: &str, rewritten: bool) -> (Scratch, WorktreeEngine) {
    let t = Scratch::new("browser");
    t.write(
        "squeal.config.json",
        r#"{
        "checks":[{"name":"browser","runner":"vitest","at":"stop","limits":{"maxParallel":1,"maxWorkers":1}}],
        "runtimeFiles":[{"project":"","tests":["a.test.mjs"],"paths":["made"],"createdByRun":true}],
        "baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}
    }"#,
    );
    if rewritten {
        fs::write(
            t.0.join("reads"),
            r#"{"a.test.mjs":{"rewritten":["made"]}}"#,
        )
        .unwrap();
    }
    t.write(".gitignore", "output/\n");
    let mut reg = t.reg();
    let log = t.0.join("refusals");
    reg.log_host = Arc::new(move |line| {
        use std::io::Write;
        writeln!(
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log)
                .unwrap(),
            "{line}"
        )
        .unwrap()
    });
    let peer = object! {"files"=>array!["a.test.mjs"],"made"=>true,"read"=>read};
    let mut e = configured(&t, lane("box", "not-run"), peer, None, reg);
    e.wake_remote(true).unwrap();
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.control().ready
    });
    assert_eq!(e.request_groups(&["browser".into()]).unwrap(), 1);
    (t, e)
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_runtime_file_read_on_the_guest_is_proved_there() {
    for (path, rewritten) in [("made", false), ("", true)] {
        let (_t, mut e) = browser(path, rewritten);
        let b = result(&mut e, 0);
        assert_eq!(b.files[0].decision, Decision::Accepted, "{path} {b:?}");
        assert_eq!(b.files[0].remote.as_deref(), Some("box"));
        assert!(e.status().files[0].current);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_unrelated_guest_only_read_keeps_its_refusal_instead_of_running_again() {
    let (t, mut e) = browser("output/unrelated", false);
    let mut b = None;
    until(|| {
        e.step(0, 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            if let Write::Results(r) = write {
                let why = e.pending_not_run().unwrap();
                assert_eq!(why["kind"], "remote-refused");
                assert!(
                    !squeal_engine::assembly::heals(why),
                    "reconnect would repeat {why}"
                );
                b = Some(r.clone());
            }
            e.ack(token).unwrap();
        }
        b.is_some()
    });
    let b = b.unwrap();
    assert_eq!(b.files[0].decision, Decision::Unknown, "{b:?}");
    assert_eq!(b.end, End::Completed);
    assert_eq!(e.status().files[0].phase, Some(Phase::Unknown));
    assert!(!e.status().files[0].current);
    let reason = b.files[0].states[0].summary.as_ref().unwrap().to_string();
    assert!(
        reason.contains("unrelated exists only on the remote"),
        "{reason}"
    );
    let log = fs::read_to_string(t.0.join("refusals")).unwrap();
    assert!(
        log.contains(&b.run.run_id) && log.contains("output/unrelated"),
        "{log}"
    );
    e.shutdown().unwrap();
}

const CONFIG: &str = r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"runtimeFiles":[{"project":"app","tests":["a.test.mjs"],"paths":["made"],"createdByRun":true}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#;

// 026-111, 026-113: absence is judged where it ran, not where it was selected.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn runtime_is_checked_on_the_machine_that_ran_the_file() {
    for (n, statement) in [
        "",
        "fs.mkdirSync('made')",
        "fs.symlinkSync('n.mjs','made')",
        "fs.writeFileSync('made','ok');fs.readFileSync('made')",
    ]
    .into_iter()
    .enumerate()
    {
        for away in [false, true] {
            let t = Scratch::new("presence");
            t.write("squeal.config.json", CONFIG);
            t.write("a.test.mjs",&format!("import test from 'node:test';import fs from 'node:fs';test('works',()=>{{{statement}}});"));
            if away {
                t.write(".gitignore", "made\n");
                t.write("made", "here");
            }
            let mut e = if away {
                loopback(&t, "node-test", "remote")
            } else {
                WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap()
            };
            let b = result(&mut e, 0);
            let file = &b.files[0];
            if n == 3 {
                assert_eq!(file.decision, Decision::Accepted, "{away} {b:?}");
                assert!(e.status().files[0].current);
            } else {
                assert_eq!(file.decision, Decision::Unknown, "{n} {away} {b:?}");
                assert_eq!(e.status().files[0].phase, Some(Phase::Unknown));
                assert!(file.states[0].summary.as_ref().unwrap().to_string().contains("createdByRun were missing or not regular files when the run ended (made)"));
            }
            e.shutdown().unwrap();
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn omitted_guest_check_fails_closed_even_when_made_here() {
    let t = Scratch::new("omitted");
    t.write("squeal.config.json", CONFIG);
    t.write("made", "here");
    let mut e = setup(&t, lane("box", "not-run"), single());
    let b = result(&mut e, 0);
    assert_eq!(b.files[0].decision, Decision::Unknown, "{b:?}");
    assert!(
        b.files[0].states[0]
            .summary
            .as_ref()
            .unwrap()
            .to_string()
            .contains("(made)")
    );
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn only_the_active_created_output_can_move_during_the_run() {
    for case in ["rewrite", "remove", "overlap", "source"] {
        let t = Scratch::new(case);
        let mut config = CONFIG.to_string();
        let mut statement = "fs.writeFileSync('made','new');".to_string();
        match case {
            "overlap" => {
                config = config.replace(
                    r#""runtimeFiles":["#,
                    r#""runtimeFiles":[{"project":"app","tests":["a.test.mjs"],"paths":["made"]},"#,
                );
            }
            "source" => {
                config = config.replace(
                    r#""runtimeFiles""#,
                    r#""inputs":["source.txt"],"runtimeFiles""#,
                );
                t.write("source.txt", "before");
                statement.push_str("fs.writeFileSync('source.txt','after');");
            }
            "remove" => {
                t.write("made", "before");
                statement = "fs.unlinkSync('made');".into();
            }
            _ => t.write("made", "before"),
        }
        t.write("squeal.config.json", &config);
        t.write("a.test.mjs",&format!("import test from 'node:test';import fs from 'node:fs';test('works',()=>{{{statement}}});"));
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        let b = result(&mut e, 0);
        let expected = match case {
            "rewrite" => Decision::Accepted,
            "remove" => Decision::Unknown,
            _ => Decision::Stale,
        };
        assert_eq!(b.files[0].decision, expected, "{case}: {b:?}");
        e.shutdown().unwrap();
    }
}
