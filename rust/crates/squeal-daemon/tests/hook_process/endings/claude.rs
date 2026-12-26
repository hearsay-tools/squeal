use super::*;

fn child(pair: &Pair<'_>, name: &str, active: bool) -> Value {
    object! {"cwd"=>pair.roots[0].name(), "hook_event_name"=>name, "agent_id"=>"child",
    "session_id"=>"session", "agent_type"=>"worker", "stop_hook_active"=>active}
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn child_block_and_release() {
    fixture::with_clone(|pair| {
        let config = pair.roots[0].path.join("squeal.config.json");
        let orig = fs::read_to_string(&config).unwrap();
        fs::write(
            config,
            orig.replacen('{', r#"{"stop":{"blockOnKnownFailures":true},"#, 1),
        )
        .unwrap();
        let d = empty_start(pair);
        let main = register(pair, ClaudeCode);
        let pin = paid(
            pair,
            ClaudeCode,
            "child",
            child(pair, "SubagentStart", false),
        );
        assert!(pin.generation() != main.generation());
        pair.child_edited();
        pair.roots[0].edit("broken", "child");
        pair.produced(&d, 0, 1, 1);
        let parent = state(pair, &main);
        let before = state(pair, &pin);
        let stop = |active| child(pair, "SubagentStop", active);
        lost_live(pair, 0, ClaudeCode, "stop", stop(false));
        let lost = state(pair, &pin);
        assert!(lost.leaving.is_some() && !lost.told_failure);
        assert_eq!(lost.delivered, before.delivered);
        let call = |active| stdout(pair.native(0, ClaudeCode, "stop", stop(active), Capture));
        let reason = format!(
            "Squeal policy stop.blockOnKnownFailures is on and 1 known failure exists at revision 1: [app] x.test.mjs > linked.\n\n{}{CURRENT}",
            failure(':')
        );
        assert_eq!(
            call(false),
            to_string(&object! {"decision"=>"block","reason"=>reason})
        );
        let blocked = delivered(pair, &pin, &lost);
        assert!(blocked.leaving.is_none());
        assert!(state(pair, &main) == parent);
        for _ in 0..2 {
            assert_eq!(call(true), "");
            writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                assert!(pin.key().resolve(tx)?.is_none() && pin.key().registration(tx)?.is_none());
                Ok(())
            })
            .unwrap();
            assert!(state(pair, &main) == parent);
        }
        assert_eq!(
            stdout(prompt(pair, ClaudeCode)),
            context_json(ClaudeCode, "UserPromptSubmit", &failure('.'))
        );
        delivered(pair, &main, &parent);
        assert_eq!(stdout(prompt(pair, ClaudeCode)), "");
        pair.shutdown(d);
    });
}

fn pending_stop(pair: &mut Pair<'_>) -> (gate::Gate, Live, Pin, Value, State) {
    let gate = gate::Gate::install(pair, r#""stop":{"waitMs":0}"#);
    let d = empty_start(pair);
    let pin = register(pair, ClaudeCode);
    let root = &pair.roots[0];
    root.edit("broken", "waiter");
    gate.entered();
    let running = root.until(&d.server, |v| {
        v["observation"]["revision"] == 1 && v["files"][0]["phase"] == "running"
    });
    let key = running["files"][0]["key"].as_js_str().unwrap();
    let stop = event(pair, ClaudeCode, "Stop");
    assert_eq!(
        stdout(pair.native(0, ClaudeCode, "stop", stop.clone(), Capture)),
        ""
    );
    let before = state(pair, &pin);
    let idle = before
        .turn
        .idle
        .as_ref()
        .expect("Stop didn't save pending work");
    assert_eq!(idle.files, ["app\0x.test.mjs"]);
    assert_eq!(idle.revision, Some(1));
    assert_eq!(
        idle.keys.as_deref().unwrap(),
        [("app\0x.test.mjs".into(), Some(key.clone()))]
    );
    (gate, d, pin, stop, before)
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn waiter_rejects_then_wakes_at_the_saved_key() {
    use squeal_daemon::waiter_lock::{self, State as Lock};
    fixture::with_clone(|pair| {
        let (gate, d, pin, stop, before) = pending_stop(pair);
        let waiter = |sink| pair.native(0, ClaudeCode, "waiter", stop.clone(), sink);
        let lock = || waiter_lock::state(pair.scratch, pin.key()).unwrap();
        let lost = waiter(BrokenStderr);
        gate::until(|| lock() == Lock::Held);
        assert_eq!(stdout(waiter(Capture)), "");
        gate.release();
        pair.produced(&d, 0, 1, 1);
        let rejected = lost.finish();
        assert_eq!((rejected.code, rejected.out.as_deref()), (2, Some("")));
        assert!(lock() == Lock::Free && state(pair, &pin) == before);
        let wake = waiter(Capture).finish();
        assert_eq!(wake.code, 2);
        assert_eq!(wake.out.as_deref(), Some(""));
        assert_eq!(wake.err, failure('.'));
        let after = delivered(pair, &pin, &before);
        assert!(lock() == Lock::Free && after.stamp != before.stamp);
        for _ in 0..2 {
            assert_eq!(stdout(prompt(pair, ClaudeCode)), "");
        }
        gate.twice();
        assert_eq!(
            stdout(pair.native(
                0,
                ClaudeCode,
                "session-end",
                event(pair, ClaudeCode, "SessionEnd"),
                Capture
            )),
            ""
        );
        assert!(lock() == Lock::Absent);
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn private_waiter_rejects_then_wakes_without_restarting_the_clone() {
    fixture::with_clone(|pair| {
        let (gate, d, pin, stop, before) = pending_stop(pair);
        gate.release();
        pair.produced(&d, 0, 1, 1);
        gate.twice();
        pair.shutdown(d);
        let launches = pair.launcher.launches();
        assert!(state(pair, &pin) == before);
        let waiter = |sink| {
            pair.native(0, ClaudeCode, "waiter", stop.clone(), sink)
                .finish()
        };
        let lost = waiter(BrokenStderr);
        assert_eq!((lost.code, lost.out.as_deref()), (2, Some("")));
        assert!(state(pair, &pin) == before);
        let wake = waiter(Capture);
        assert_eq!((wake.code, wake.out.as_deref()), (2, Some("")));
        assert_eq!(wake.err, crate::history::failure(false));
        assert!(delivered(pair, &pin, &before).stamp != before.stamp);
        assert_eq!(pair.launcher.launches(), launches);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn private_waiter_trims_a_rekey_then_reselects_for_timeout_seen() {
    fixture::with_clone(|pair| {
        let (gate, d, pin, stop, before) = pending_stop(pair);
        gate.release();
        pair.produced(&d, 0, 1, 1);
        gate.twice();
        pair.roots[0].edit("good", "new key");
        pair.produced(&d, 0, 2, 0);
        // With the daemon gone, the reads below and the waiter would each be the store's last
        // connection in turn. The last one to close folds the log back under an exclusive lock,
        // and the next one recovers it: a read beside either is refused. This one stays.
        let kept =
            rusqlite::Connection::open(pair.scratch.database(StoreKind::Main).unwrap()).unwrap();
        // A connection belongs to the store from its first read on.
        kept.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))
            .unwrap();
        pair.shutdown(d);
        let launches = pair.launcher.launches();
        assert!(state(pair, &pin) == before);
        // Bound only the caller's wait. Keep the same root settings as Stop.
        let path = pair.launcher.path.with_file_name("settings-0");
        let mut settings = parse(&fs::read_to_string(&path).unwrap()).unwrap();
        let Value::Object(ref mut fields) = settings else {
            panic!()
        };
        fields.insert(
            "env",
            object! {"CLAUDE_CODE_SESSION_ATTENDED"=>"1", "SQUEAL_WAITER_TIMEOUT_MS"=>"1500"},
        );
        fs::write(path, to_string(&settings)).unwrap();
        let call = pair.native(0, ClaudeCode, "waiter", stop, Capture);
        gate::until(|| state(pair, &pin).turn.idle.unwrap().files.is_empty());
        let trimmed = state(pair, &pin);
        assert_eq!(trimmed.seen, before.seen);
        assert_eq!(stdout(call), "");
        let after = state(pair, &pin);
        assert!(after.seen > before.seen && after.stamp == before.stamp);
        assert_eq!(after.delivered, before.delivered);
        assert!(!after.told_failure && after.turn == trimmed.turn);
        assert_eq!(pair.launcher.launches(), launches);
        drop(kept);
    });
}
