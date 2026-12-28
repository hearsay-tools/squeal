//! The first, unstored StopSlow turn read competes with other live reads.
use super::*;

// Arm only after Slow binds. For Admit the caller has also bound Fast. Join
// before driving Fast: a competing End would be a real mutation, not this cut.
fn with_slow<T>(
    case: &Case,
    stamp: &Stamp,
    slow_first: bool,
    read: impl FnOnce() -> Result<T>,
) -> T {
    let (slow_gate, other_gate) = gates(slow_first);
    let (bound, ready) = mpsc::channel();
    let service = &case.f.service;
    thread::scope(|scope| {
        let slow = scope.spawn(move || {
            let hook = entry(Event::StopSlow { guarded: false });
            let value = service
                .event(
                    &case.f.settings.root,
                    &case.id,
                    &hook,
                    end(),
                    |ctx, hook| {
                        bound.send(()).unwrap();
                        slow_gate();
                        ctx.admit_native(hook, &Prior::Expected(stamp.clone()))
                    },
                )
                .expect("direct Slow refused");
            assert_eq!(Step::slow_calls(), (0, 0));
            assert!(matches!(Reply::decode(&value).unwrap(), Reply::Answer {
                generation: Some(g), report: None, answer: Answer::Silent
            } if g == stamp.generation));
        });
        ready.recv_timeout(Duration::from_secs(3)).unwrap();
        other_gate();
        let result = read();
        drop(PIN_WAIT.take());
        let value = result.expect("competing read refused");
        slow.join().unwrap();
        value
    })
}

fn prior(case: &Case, stamp: &Stamp, slow_first: bool, ctx: &Live<'_>, hook: &Hook) {
    let mark = with_slow(case, stamp, slow_first, || {
        ctx.compare_native_prior(hook, &Prior::Expected(stamp.clone()))
    });
    assert!(mark.is_none());
}

fn compare(slow_first: bool) {
    let case = Case::new();
    let stamp = fast(&case).unwrap();
    case.f
        .service
        .event(
            &case.f.settings.root,
            &case.id,
            &fast_hook(),
            end(),
            |ctx, hook| {
                prior(&case, &stamp, slow_first, ctx, hook);
                Ok(Miss)
            },
        )
        .unwrap();
    assert!(fast(&case).unwrap() == stamp);
}

#[test]
fn slow_then_fast_admit() {
    compare(true);
}

#[test]
fn fast_admit_then_slow() {
    compare(false);
}

fn preflight(slow_first: bool) {
    let case = Case::new();
    let stamp = fast(&case).unwrap();
    assert!(with_slow(&case, &stamp, slow_first, || fast(&case)) == stamp);
}

#[test]
fn slow_then_fast_preflight() {
    preflight(true);
}

#[test]
fn fast_preflight_then_slow() {
    preflight(false);
}

#[test]
fn slow_then_idle_poll() {
    let case = Case::new();
    let stamp = fast(&case).unwrap();
    let token = case.issue();
    let next = pending(Ok(with_slow(&case, &stamp, true, || {
        case.call(Action::Poll(token.clone()), end())
    })));
    assert!(next != token);
    assert!(matches!(
        case.call(Action::Poll(token), end()),
        Err(Refusal::Conflict)
    ));
    case.call(Action::Cancel(next), end()).unwrap();
}

#[test]
fn slow_then_idle_cancel() {
    let case = Case::new();
    let stamp = fast(&case).unwrap();
    let token = case.issue();
    let action = Action::Cancel(token.clone());
    assert!(
        with_slow(&case, &stamp, true, || case.call(action.clone(), end()))
            .matches_control(&action)
    );
    assert!(fast(&case).unwrap() == stamp);
    assert!(matches!(
        case.call(Action::Poll(token), end()),
        Err(Refusal::Conflict)
    ));
}

// A real edit runs until the test releases it. Publish 'entered' only after
// installing the watcher, so neither the race nor completion relies on sleeps.
// The run that confirms the failure finds 'go' there: no event has to come for
// it, and macOS can lose those of the first moments of a watcher (032-1085).
const RUNNING: &str = r#"import test from 'node:test';
import {existsSync, watch, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
test('owed', {timeout: 15000}, async () => {
  const dir = tmpdir();
  await new Promise(resolve => {
    const look = () => {
      if (existsSync(dir + '/go')) { gate.close(); resolve(); }
    };
    const gate = watch(dir, look);
    writeFileSync(dir + '/entered', '');
    look();
  });
  throw Error('broken');
});"#;

fn running() -> (Case, crate::registration::Handle) {
    let mut f = Fixture::new();
    let s = &mut f.settings;
    s.node = std::env::var_os("SQUEAL_NODE").unwrap().into();
    s.env.insert(
        "PATH".into(),
        squeal_worktree::path_first(&s.node, None).unwrap(),
    );
    s.bundle = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../plugins/claude-code/dist/cli/squeal.mjs"
    )
    .into();
    let peer = std::env::var("SQUEAL_PEER_NODE").unwrap();
    // Guard End at this revision so fast_fixture can count attempts. There
    // is no known failure or required group while the file is running.
    let config = format!(
        r#"{{
        "nodeTest":[{{"name":"app","node":"{peer}","include":["**/*.test.mjs"]}}],
        "coverage":{{"enabled":false}},"lint":{{"enabled":false}},"complexity":{{"enabled":false}},
        "stop":{{"waitMs":0,"blockOnKnownFailures":true}}
    }}"#
    );
    fs::write(s.root.join("squeal.config.json"), config).unwrap();
    fs::create_dir(s.root.join("node_modules")).unwrap();
    let id = f.register();
    let handle = f
        .service
        .registry
        .lock()
        .unwrap()
        .active(&f.settings.root, &id, end())
        .unwrap()
        .handle
        .clone();
    handle.evidence(end()).unwrap();
    f.service
        .dispatch(
            Request::HookLifecycle {
                root: f.settings.root.clone(),
                hook: Hook {
                    harness: Harness::ClaudeCode,
                    session: "s".into(),
                    agent: "main".into(),
                    action: Lifecycle::Open {
                        origin: Origin::InTurn { primed: false },
                        process: None,
                    },
                },
            },
            end(),
        )
        .unwrap();
    fs::write(f.settings.root.join("x.test.mjs"), RUNNING).unwrap();
    wait(|| handle.temp().join("entered").exists());
    let hook = entry(Event::Wait { timeout_ms: 60_000 });
    (Case { f, id, hook }, handle)
}

fn end_running(slow_first: bool) {
    thread_local! { static ENDS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
    let (case, handle) = running();
    let evidence = handle.fresh(end()).unwrap();
    let [file] = evidence.files.as_slice() else {
        panic!("expected one running file")
    };
    assert!(!file.required && matches!(file.phase, Some(squeal_scheduler::Phase::Running(_))));
    let key = file.verified_key().unwrap();
    let stamp = fast(&case).unwrap();
    let token = pending(case.call(case.hook.action.clone(), end()));
    let service = &case.f.service;
    let value = service
        .event(
            &case.f.settings.root,
            &case.id,
            &fast_hook(),
            end(),
            |ctx, hook| {
                prior(&case, &stamp, slow_first, ctx, hook);
                let c = &ctx.pins.as_ref().unwrap().0;
                writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                    assert!(c.turn(tx)?.idle.is_none());
                    assert!(!c.read(tx, Slot::StopWait)?.waits(Harness::ClaudeCode));
                    Ok(())
                })
                .unwrap();
                Step::take(ctx, hook)?.fast_fixture(
                    ctx,
                    None,
                    Some(|_, _| ENDS.set(ENDS.get() + 1)),
                )
            },
        )
        .unwrap();
    assert!(
        matches!(Reply::decode(&value).unwrap(), Reply::Answer { generation: Some(g), answer: Answer::Silent, report: None } if g == stamp.generation)
    );
    assert_eq!(ENDS.replace(0), 1);
    writer::snapshot(&service.scratch, StoreKind::Main, |tx| {
        let c = crate::consumers::Key::new(&evidence.worktree, "s", "main")?
            .resolve(tx)?
            .unwrap();
        assert!(c.turn_stamp(tx)?.stamp(None) == stamp);
        let idle = c.turn(tx)?.idle.expect("Fast did not commit End");
        assert_eq!(idle.revision, Some(evidence.revision));
        assert_eq!(idle.files, ["app\0x.test.mjs"]);
        assert_eq!(
            idle.keys,
            Some(vec![("app\0x.test.mjs".into(), Some(key.into()))])
        );
        Ok(())
    })
    .unwrap();
    fs::write(handle.temp().join("go"), "").unwrap();
    wait(|| {
        handle
            .last()
            .is_ok_and(|o| !o.running && o.notifications == 1)
    });
    let Reply::Answer {
        answer: Answer::Wake(text),
        report: Some(report),
        ..
    } = case.call(Action::Poll(token), end()).unwrap()
    else {
        panic!("original waiter lost its wake")
    };
    assert!(text.as_str().unwrap().contains("owed"));
    case.vote(report, true).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn slow_then_fast_saves_running_key() {
    end_running(true);
}

#[test]
#[ignore = "requires paired Node executables"]
fn fast_then_slow_saves_running_key() {
    end_running(false);
}
