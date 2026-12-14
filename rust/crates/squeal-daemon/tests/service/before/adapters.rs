use super::*;
use squeal_hooks::{
    Harness::*,
    before::{Command, Plan},
};

fn assert_allowed(reply: Reply, harness: Harness, g: &Generation) {
    let Reply::Answer {
        generation: Some(seen),
        report: None,
        answer,
    } = reply
    else {
        panic!("expected a bare allow")
    };
    assert!(g == &seen);
    assert!(match harness {
        Pi | OpenCode => answer == Answer::Reason(None),
        _ => answer == Answer::Silent,
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn shell_misses_and_spends_follow_the_normalized_harness_and_preserve_pi_idle() {
    for h in [ClaudeCode, Codex, Antigravity, Pi, OpenCode] {
        let mut f = Fixture::new();
        configure(&mut f.settings);
        let s = &f.service;
        let id = f.register();
        let owner = ready(s, &f.settings, &id);
        let g = start(s, &f.settings, h);
        let call = |hook| send(s, &f.settings, &id, hook).unwrap();
        let mut relative = command(&f.settings, h);
        let Action::Prepare(p) = &mut relative.action else {
            unreachable!()
        };
        let Event::Before { cwd, .. } = &mut p.event else {
            unreachable!()
        };
        *cwd = ".".into();
        let shell = h.traits().shell_tool;
        for miss in [
            relative,
            before(&f.settings, h, shell, Some("echo node --test x.test.mjs")),
            before(&f.settings, h, shell, None),
        ] {
            assert_allowed(call(miss), h, &g);
            assert_eq!(state(s, &f.settings), (h == Pi, None));
        }
        let cmd = || call(command(&f.settings, h));
        let Reply::Answer {
            generation: Some(seen),
            report: None,
            answer,
        } = cmd()
        else {
            panic!("expected a denial")
        };
        assert!(seen == g);
        assert!(match h {
            Pi | OpenCode => matches!(answer, Answer::Reason(Some(_))),
            _ => matches!(answer, Answer::Deny(_)),
        });
        let rev = owner.hook_status(end()).unwrap().revision;
        for _ in 0..2 {
            assert_allowed(cmd(), h, &g);
            assert_eq!(state(s, &f.settings), (h == Pi, Some(rev)));
        }
    }
}

#[test]
fn unregistered_command_neither_opens_nor_spends() {
    let f = Fixture::new();
    let id = f.register();
    let r = send(
        &f.service,
        &f.settings,
        &id,
        before(&f.settings, ClaudeCode, "Bash", Some("vitest run")),
    )
    .unwrap();
    assert!(matches!(
        r,
        Reply::Answer {
            generation: None,
            report: None,
            answer: Answer::Silent
        }
    ));
    let wt = squeal_keys::files::worktree_id(f.settings.root.to_str().unwrap());
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        assert!(Key::new(&wt, "s", "main")?.resolve(tx)?.is_none());
        Ok(())
    })
    .unwrap();
}

#[test]
fn unproved_pytest_reserves_the_test_turn_without_spending_or_resuming_pi() {
    let f = Fixture::new();
    let s = &f.service;
    let id = f.register();
    let g = start(s, &f.settings, Pi);
    s.unregister(&f.settings.root, &id, end()).unwrap();
    // Leave this new registration at the initial journal fence. It cannot
    // acquire evidence, but must take the same test-command path as JS.
    let config = f.settings.root.join("squeal.config.json");
    fs::write(
        &config,
        r#"{"testCommand":{"denyWhenCurrent":true},"pytest":[{"name":"py","include":["test_*.py"]}]}"#,
    ).unwrap();
    let release = f.stall();
    let id = f.register();
    let hook = before(&f.settings, Pi, "bash", Some("pytest test_a.py"));
    let mut reservation = None;
    let outcome = s.event(&f.settings.root, &id, &hook, end(), |ctx, hook| {
        let Action::Prepare(p) = &hook.action else {
            unreachable!()
        };
        let source = crate::commands::Source::read(ctx.env, ctx.env.root(), Pi, &p.event).unwrap();
        let recognized = source.plan(|plan| {
            let Plan::Test { request, .. } = plan else {
                return None;
            };
            Some(matches!(request.command(), Command::Pytest { .. }))
        });
        assert_eq!(recognized, Some(true));
        hooks::drive::Step::take(ctx, hook)?.before_fixture(ctx, |r| reservation = Some(r))
    });
    fs::write(&config, "{}").unwrap();
    release.send(()).unwrap();
    assert_eq!(reservation, Some(Ok(())));
    assert_allowed(Reply::decode(&outcome.unwrap()).unwrap(), Pi, &g);
    assert_eq!(state(s, &f.settings), (true, None));
}

#[test]
fn no_first_observation_is_not_proof_for_a_recognized_command() {
    let f = Fixture::new();
    let s = &f.service;
    let id = f.register();
    let g = start(s, &f.settings, Pi);
    s.unregister(&f.settings.root, &id, end()).unwrap();
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"testCommand":{"denyWhenCurrent":true}}"#,
    )
    .unwrap();
    let release = f.stall();
    let id = f.register();
    let hook = before(&f.settings, Pi, "bash", Some("vitest run"));
    let outcome = s.event(&f.settings.root, &id, &hook, end(), |ctx, hook| {
        assert!(
            ctx.engine()
                .unwrap()
                .last()
                .is_err_and(|e| e.kind() == std::io::ErrorKind::WouldBlock)
        );
        let Action::Prepare(p) = &hook.action else {
            unreachable!()
        };
        let source = crate::commands::Source::read(ctx.env, ctx.env.root(), Pi, &p.event).unwrap();
        assert_eq!(
            source.plan(|p| Some(matches!(p, Plan::Test { .. }))),
            Some(true)
        );
        hooks::drive(ctx, hook)
    });
    release.send(()).unwrap();
    assert_allowed(Reply::decode(&outcome.unwrap()).unwrap(), Pi, &g);
    assert_eq!(state(s, &f.settings), (true, None));
}
