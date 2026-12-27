//! 032-154: the old pre-drive rendezvous proved admission, not exclusion.
//! Its panic did not identify a reply. Do not infer a silent loser from it.
//!
//! Separate publication probe (22/26, disposable fixture as below): after
//! ready and open, take independent read-only s.event calls, bind the owner,
//! then read owner.fresh followed immediately by ctx.presence. On cut 79
//! (zero-based), evidence.ready was true but presence.scanned was false.
//! cut.command returned InvalidQuery; with a new presence (scanned=true)
//! that same cut yielded a denial candidate. Neither projection wrote.
//! registration/drive.rs can send the fresh reply before publishing the
//! loop observation that presence reads. This can refuse even the first
//! command as Unavailable. Keep that failure distinct, never retry a spend.
use super::*;
use hooks::drive::Step;

// Keep the refusal or answer kind in failures, never the payload or generation.
#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Deny,
    Silent,
    Refused(Refusal),
}

fn decision(result: crate::socket::Reply, expected: &Generation) -> Decision {
    let value = match result {
        Ok(value) => value,
        Err(reason) => return Decision::Refused(reason),
    };
    match Reply::decode(&value).unwrap() {
        Reply::Answer {
            generation,
            report,
            answer,
        } => {
            assert!(generation.as_ref() == Some(expected), "wrong generation");
            assert!(report.is_none(), "unexpected held report");
            match answer {
                Answer::Deny(_) => Decision::Deny,
                Answer::Silent => Decision::Silent,
                other => panic!("unexpected answer: {:?}", std::mem::discriminant(&other)),
            }
        }
        other => panic!("unexpected reply: {:?}", std::mem::discriminant(&other)),
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn simultaneous_commands_have_one_durable_winner() {
    let mut f = Fixture::new();
    configure(&mut f.settings);
    let s = &f.service;
    let id = f.register();
    let h = ready(s, &f.settings, &id);
    let g = open(s, &f.settings);
    let hook = command(&f.settings, Harness::ClaudeCode);
    let root = &f.settings.root;
    let mut competing = None;
    let contender = || {
        s.event(root, &id, &hook, end(), |ctx, hook| {
            Step::take(ctx, hook)?.before_fixture(ctx, |result| competing = Some(result))
        })
    };
    let winner = s.event(root, &id, &hook, end(), |ctx, hook| {
        Step::take(ctx, hook)?.before_fixture(ctx, |reserved| {
            assert_eq!(reserved, Ok(()));
            // Join is the barrier: do not even read the slot until the other
            // command has attempted a real reservation on this same turn.
            let loser = thread::scope(|scope| scope.spawn(contender).join().unwrap());
            assert_eq!(decision(loser, &g), Decision::Refused(Refusal::Busy));
            assert_eq!(state(s, &f.settings), (true, None));
        })
    });
    assert_eq!(decision(winner, &g), Decision::Deny);
    assert_eq!(competing, Some(Err(Refusal::Busy)));
    assert_spent_and_two_silent_calls(&f, &id, &h, &g);
}

fn assert_spent_and_two_silent_calls(f: &Fixture, id: &str, h: &Handle, g: &Generation) {
    let s = &f.service;
    let rev = h.hook_status(end()).unwrap().revision;
    assert_eq!(state(s, &f.settings), (false, Some(rev)));
    for _ in 0..2 {
        let hook = command(&f.settings, Harness::ClaudeCode);
        let result = s.dispatch(
            Request::Hook {
                root: f.settings.root.clone(),
                registration: id.into(),
                hook,
            },
            end(),
        );
        assert_eq!(decision(result, g), Decision::Silent);
        assert_eq!(state(s, &f.settings), (false, Some(rev)));
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn serialized_commands_after_both_callers_pin_the_turn() {
    for idle in [true, false] {
        let mut f = Fixture::new();
        configure(&mut f.settings);
        let s = &f.service;
        let id = f.register();
        let h = ready(s, &f.settings, &id);
        let g = open(s, &f.settings);
        let root = &f.settings.root;
        if !idle {
            let read = before(&f.settings, Harness::ClaudeCode, "Read", None);
            assert_eq!(
                decision(s.event(root, &id, &read, end(), hooks::drive), &g),
                Decision::Silent
            );
        }
        assert_eq!(state(s, &f.settings), (idle, None));
        let hook = command(&f.settings, Harness::ClaudeCode);
        // Force the schedule allowed by the former pre-drive rendezvous:
        // both calls admitted, one complete before the other even reserves.
        let delayed = s.event(root, &id, &hook, end(), |ctx, hook| {
            let first = s.event(root, &id, hook, end(), hooks::drive);
            assert_eq!(decision(first, &g), Decision::Deny, "idle={idle}");
            hooks::drive(ctx, hook)
        });
        // Taking idle rotates the pin. An already-active turn keeps it and
        // the delayed caller can read the spent slot instead.
        let expected = if idle {
            Decision::Refused(Refusal::Conflict)
        } else {
            Decision::Silent
        };
        assert_eq!(decision(delayed, &g), expected, "idle={idle}");
        assert_spent_and_two_silent_calls(&f, &id, &h, &g);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_withdrawn_key_cannot_spend_and_the_new_failure_can() {
    let mut f = Fixture::new();
    configure(&mut f.settings);
    let s = &f.service;
    let id = f.register();
    let h = ready(s, &f.settings, &id);
    open(s, &f.settings);
    let old = h.evidence(end()).unwrap();
    assert!(old.files[0].current);
    fs::write(
        f.settings.root.join("x.test.mjs"),
        r#"import test from 'node:test';
        import { existsSync } from 'node:fs'; import { tmpdir } from 'node:os';
        import { setTimeout } from 'node:timers/promises';
        test('works', async () => {
            const by = Date.now() + 15000;
            while (!existsSync(tmpdir() + '/go')) {
                if (Date.now() > by) throw Error('timed out'); await setTimeout(10);
            }
            throw Error('new failure');
        });"#,
    )
    .unwrap();
    wait(|| {
        h.hook_status(end()).is_ok_and(|e| {
            e.files
                .first()
                .is_some_and(|f| matches!(f.phase, Some(squeal_scheduler::Phase::Running(_))))
        })
    });
    let pending = h.hook_status(end()).unwrap();
    assert!(pending.withdrawals > old.withdrawals);
    assert_ne!(old.files[0].key, pending.files[0].key);
    assert!(!pending.files[0].current);
    let run = || {
        let by = end();
        loop {
            let hook = command(&f.settings, Harness::ClaudeCode);
            match send(s, &f.settings, &id, hook) {
                // macOS can tell of the edit above during this read, or before
                // its check. The hook then has no answer and spends nothing.
                Err(e @ (Refusal::Busy | Refusal::Unavailable))
                    if cfg!(target_os = "macos") && Instant::now() < by =>
                {
                    eprintln!("{e:?}: asked again");
                    std::thread::sleep(Duration::from_millis(10));
                }
                reply => return reply.unwrap(),
            }
        }
    };
    assert!(matches!(
        run(),
        Reply::Answer {
            report: None,
            answer: Answer::Silent,
            ..
        }
    ));
    assert_eq!(state(s, &f.settings), (false, None));
    fs::write(h.temp().join("go"), "").unwrap();
    ready(s, &f.settings, &id);
    let Reply::Answer {
        report: None,
        answer: Answer::Deny(text),
        ..
    } = run()
    else {
        panic!("current failure should deny")
    };
    assert!(text.as_str().unwrap().contains("new failure"));
    assert_eq!(state(s, &f.settings), (false, Some(pending.revision)));
    assert!(matches!(
        run(),
        Reply::Answer {
            report: None,
            answer: Answer::Silent,
            ..
        }
    ));
}

#[test]
#[ignore = "requires paired Node executables"]
fn same_session_and_agent_at_two_linked_roots_never_borrow_a_slot_or_cwd() {
    let mut f = Fixture::new();
    let mut peer = f.settings.clone();
    peer.root = f.settings.root.parent().unwrap().join("peer");
    repo::git(
        &f.settings.root,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            peer.root.to_str().unwrap(),
        ],
    );
    configure(&mut f.settings);
    configure(&mut peer);
    let s = &f.service;
    let id = f.register();
    let other = s.register(peer.clone(), None, end()).unwrap()["registration"]
        .as_str()
        .unwrap()
        .to_owned();
    ready(s, &f.settings, &id);
    ready(s, &peer, &other);
    let harness = Harness::Codex;
    let g = start(s, &f.settings, harness);
    let g2 = start(s, &peer, harness);
    assert!(g != g2);
    let peer_cmd = command(&peer, harness);
    assert!(matches!(
        send(s, &f.settings, &id, peer_cmd.clone()).unwrap(),
        Reply::Answer {
            report: None,
            answer: Answer::Silent,
            ..
        }
    ));
    assert_eq!(state(s, &f.settings), (false, None));
    assert_eq!(state(s, &peer), (true, None));
    for (settings, registration, expected) in [(&peer, &other, g2), (&f.settings, &id, g)] {
        let run = || send(s, settings, registration, command(settings, harness)).unwrap();
        let Reply::Answer {
            generation: Some(seen),
            report: None,
            answer: Answer::Deny(_),
        } = run()
        else {
            panic!("expected a denial on this worktree")
        };
        assert!(seen == expected);
        assert!(state(s, settings).1.is_some());
        assert!(matches!(
            run(),
            Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            }
        ));
    }
}
