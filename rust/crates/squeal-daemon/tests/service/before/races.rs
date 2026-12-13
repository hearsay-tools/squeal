use super::*;

#[test]
#[ignore = "requires paired Node executables"]
fn simultaneous_commands_have_one_durable_winner() {
    let mut f = Fixture::new();
    configure(&mut f.settings);
    let s = &f.service;
    let id = f.register();
    let h = ready(s, &f.settings, &id);
    open(s, &f.settings);
    let (a, b) = mpsc::sync_channel(1);
    let (c, d) = mpsc::sync_channel(1);
    let hook = command(&f.settings, Harness::ClaudeCode);
    let outcomes = thread::scope(|scope| {
        let other = scope.spawn(|| {
            let wait = d;
            s.event(&f.settings.root, &id, &hook, end(), |ctx, hook| {
                a.send(()).unwrap();
                wait.recv_timeout(Duration::from_secs(5)).unwrap();
                hooks::drive(ctx, hook)
            })
        });
        b.recv_timeout(Duration::from_secs(5)).unwrap();
        let here = s.event(&f.settings.root, &id, &hook, end(), |ctx, hook| {
            c.send(()).unwrap();
            hooks::drive(ctx, hook)
        });
        [here, other.join().unwrap()]
    });
    let mut winners = 0;
    for result in outcomes {
        match result {
            Ok(v)
                if matches!(
                    Reply::decode(&v).unwrap(),
                    Reply::Answer {
                        report: None,
                        answer: Answer::Deny(_),
                        ..
                    }
                ) =>
            {
                winners += 1
            }
            Err(Refusal::Busy | Refusal::Conflict) => (),
            _ => panic!("unexpected concurrent decision"),
        }
    }
    assert_eq!(winners, 1);
    let rev = h.hook_status(end()).unwrap().revision;
    for _ in 0..2 {
        assert_eq!(state(s, &f.settings), (false, Some(rev)));
        assert!(matches!(
            send(s, &f.settings, &id, hook.clone()).unwrap(),
            Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            }
        ));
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
        send(
            s,
            &f.settings,
            &id,
            command(&f.settings, Harness::ClaudeCode),
        )
        .unwrap()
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
