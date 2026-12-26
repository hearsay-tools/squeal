//! Run the same Before step through both checked no-engine owners.
use super::*;
use crate::{
    receipts::{Private, PrivateError, Suspended},
    service::{HistoryAccess, HistoryRequest},
};
use squeal_hooks::{ReportId, news::Kind::*};

fn peer(f: &Fixture, hook: Hook, epoch: Option<&str>) -> Result<(Reply, String), Refusal> {
    let mut bound = String::new();
    let value = HistoryAccess(&f.service).admit(
        &f.settings,
        &hook,
        epoch.map_or(HistoryRequest::Prepare(None), HistoryRequest::Bound),
        end(),
        |h| {
            bound = h.epoch().to_owned();
            Ok(hooks::drive(h.call()?, &hook)?.encode()?)
        },
    )?;
    Ok((Reply::decode(&value).unwrap(), bound))
}

fn allow(reply: Reply, g: &Generation) {
    assert!(
        matches!(reply, Reply::Answer { generation: Some(seen), report: None, answer: Answer::Silent } if seen == *g)
    );
}

fn edit(settings: &Settings) -> Hook {
    before(settings, Harness::ClaudeCode, "Write", None)
}

#[test]
fn peer_edit_without_regressions_resumes() {
    let f = Fixture::new();
    let g = open(&f.service, &f.settings);
    allow(peer(&f, edit(&f.settings), None).unwrap().0, &g);
    assert_eq!(state(&f.service, &f.settings), (false, None));
}

// A real settled result and paid registration, then a regression and a
// first failure in the same file. Retire the only engine before the call.
fn regression() -> (Fixture, Generation) {
    let mut f = Fixture::new();
    configure(&mut f.settings);
    let s = &f.service;
    let id = f.register();
    let h = ready(s, &f.settings, &id);
    let g = open(s, &f.settings);
    let paid = prepare("main", Some(g.clone()));
    let Reply::Answer {
        report: Some(r), ..
    } = send(s, &f.settings, &id, paid).unwrap()
    else {
        panic!("expected registration")
    };
    peek::vote(&f, &id, r, true).unwrap();
    peek::change(&f, &h, peek::BROKEN);
    s.unregister(&f.settings.root, &id, end()).unwrap();
    assert_eq!(
        peek::recorded(&s.scratch, &f.settings),
        [FirstSeenFail, PassToFail]
    );
    assert_eq!(state(s, &f.settings), (true, None));
    (f, g)
}

fn denied(reply: Reply, g: &Generation) -> ReportId {
    let Reply::Answer {
        generation: Some(seen),
        report: Some(report),
        answer: Answer::Deny(text),
    } = reply
    else {
        panic!("expected held denial")
    };
    assert!(seen == *g);
    let text = text.as_str().unwrap();
    assert!(
        text.contains("works")
            && text.contains("stale")
            && text.contains("denied this Write call")
            && !text.contains("first")
    );
    report
}

fn vote(f: &Fixture, epoch: &str, report: ReportId, accepted: bool) -> Result<(), Refusal> {
    let call = Hook {
        action: Action::Verdict { report, accepted },
        ..prepare("main", None)
    };
    let (reply, bound) = peer(f, call.clone(), Some(epoch))?;
    assert_eq!(bound, epoch);
    assert!(reply.matches_control(&call.action));
    Ok(())
}

#[test]
#[ignore = "requires paired Node executables"]
fn peer_regression_rejects_lost_votes_and_pays_only_the_stale_regression() {
    let (f, g) = regression();
    let offer = || {
        let (reply, epoch) = peer(&f, edit(&f.settings), None).unwrap();
        (denied(reply, &g), epoch)
    };
    let (lost, epoch) = offer();
    // A real engine admission invalidates the entire original epoch, even
    // if this root is back to history by the time the late vote arrives.
    let id = f.register();
    f.service.unregister(&f.settings.root, &id, end()).unwrap();
    assert_eq!(vote(&f, &epoch, lost, true), Err(Refusal::Conflict));
    let (negative, epoch) = offer();
    vote(&f, &epoch, negative.clone(), false).unwrap();
    assert_eq!(state(&f.service, &f.settings), (true, None));
    let (accepted, next) = offer();
    assert_eq!(next, epoch);
    assert_eq!(vote(&f, &epoch, negative, true), Err(Refusal::Conflict));
    vote(&f, &next, accepted, true).unwrap();
    for _ in 0..2 {
        allow(peer(&f, edit(&f.settings), None).unwrap().0, &g);
        assert_eq!(state(&f.service, &f.settings), (false, None));
        assert_eq!(
            peek::recorded(&f.service.scratch, &f.settings),
            [FirstSeenFail]
        );
    }
}

fn release(mut f: Fixture) -> (tempfile::TempDir, Scratch, Settings) {
    let dir = std::mem::replace(&mut f._tmp, tempfile::tempdir().unwrap());
    (dir, f.service.scratch.clone(), f.settings.clone())
}

fn private(
    scratch: &Scratch,
    settings: &Settings,
    call: Hook,
) -> (Reply, Option<Suspended<hooks::Continuation>>) {
    let mut owner = Private::<hooks::Continuation>::open(scratch, &settings.root, end()).unwrap();
    let (reply, pin) = owner
        .with_call(settings, &call, None, |ctx| {
            let reply = hooks::drive(ctx, &call)?;
            Ok((reply.encode()?, ctx.pins.as_ref().unwrap().1.clone()))
        })
        .unwrap();
    let reply = Reply::decode(&reply).unwrap();
    let pending = match &reply {
        Reply::Answer {
            report: Some(r), ..
        } => Some(owner.suspend(pin, r.clone()).unwrap()),
        Reply::Answer { report: None, .. } => {
            owner.close().unwrap();
            None
        }
        _ => panic!("not a terminal Before reply"),
    };
    (reply, pending)
}

#[test]
#[ignore = "requires paired Node executables"]
fn private_output_loss_expiry_and_rejection_preserve_the_exact_peek() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let (f, g) = regression();
    let (_dir, scratch, settings) = release(f);
    let offer = || {
        assert_eq!(stored(&scratch, &settings), (true, None));
        assert_eq!(
            peek::recorded(&scratch, &settings),
            [FirstSeenFail, PassToFail]
        );
        let (reply, held) = private(&scratch, &settings, edit(&settings));
        (held.unwrap(), denied(reply, &g))
    };
    drop(offer()); // EOF, no verdict
    let (held, id) = offer();
    assert!(matches!(
        held.verdict(
            &id,
            true,
            hooks::now().unwrap(),
            Instant::now(),
            |_, _, _, _| panic!()
        ),
        Err(PrivateError::Expired)
    ));
    for accepted in [false, true] {
        let (held, id) = offer();
        let result = held
            .verdict(
                &id,
                accepted,
                hooks::now().unwrap(),
                end(),
                |_, _, _, _| panic!(),
            )
            .unwrap();
        assert_eq!(result.is_some(), accepted);
    }
    assert_eq!(stored(&scratch, &settings), (false, None));
    for _ in 0..2 {
        allow(private(&scratch, &settings, edit(&settings)).0, &g);
        assert_eq!(peek::recorded(&scratch, &settings), [FirstSeenFail]);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn retired_current_command_is_a_miss_and_resumes_without_spending_or_hearing_news() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    use hooks::drive::{Applied, immediate};
    for private_call in [false, true] {
        let (f, g) = regression();
        let cmd = command(&f.settings, Harness::ClaudeCode);
        HistoryAccess(&f.service)
            .admit(
                &f.settings,
                &cmd,
                HistoryRequest::Prepare(None),
                end(),
                |h| {
                    let ctx = h.call()?;
                    for write in [
                        settlement::Action::CountHold { holds: 0 },
                        settlement::Action::Leaving(Some(hooks::now()?)),
                    ] {
                        assert_eq!(immediate(ctx, write, |_| Ok(true))?, Applied::Done);
                    }
                    Ok(object! {})
                },
            )
            .unwrap();
        let verify = |scratch: &Scratch, settings: &Settings| {
            assert_eq!(stored(scratch, settings), (false, None));
            assert_eq!(
                peek::recorded(scratch, settings),
                [FirstSeenFail, PassToFail]
            );
            let wt = squeal_keys::files::worktree_id(settings.root.to_str().unwrap());
            writer::snapshot(scratch, StoreKind::Main, |tx| {
                let c = Key::new(&wt, "s", "main")?.resolve(tx)?.unwrap();
                assert_eq!(c.turn(tx)?.holds, 1);
                assert!(c.read(tx, Slot::Leaving)?.stored().is_none());
                Ok(())
            })
            .unwrap();
        };
        if private_call {
            let (_dir, scratch, settings) = release(f);
            allow(private(&scratch, &settings, cmd).0, &g);
            verify(&scratch, &settings);
            // Turning interruption off must not silently pay the pending regression.
            fs::write(
                settings.root.join("squeal.config.json"),
                r#"{"interrupt":{"onRegression":false}}"#,
            )
            .unwrap();
            allow(private(&scratch, &settings, edit(&settings)).0, &g);
            verify(&scratch, &settings);
        } else {
            allow(peer(&f, cmd, None).unwrap().0, &g);
            verify(&f.service.scratch, &f.settings);
        }
    }
}

#[test]
fn native_shell_misses_resume_without_a_host_or_git() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    for harness in [Harness::ClaudeCode, Harness::Codex, Harness::Antigravity] {
        let mut f = Fixture::new();
        let id = f.register();
        let g = start(&f.service, &f.settings, harness);
        f.service.unregister(&f.settings.root, &id, end()).unwrap();
        let trap = f.settings.root.parent().unwrap().join("trap");
        fs::write(&trap, "#!/bin/sh\n: > \"$0.called\"\nexit 1\n").unwrap();
        fs::set_permissions(&trap, fs::Permissions::from_mode(0o700)).unwrap();
        f.settings.git = trap.clone();
        f.settings.node = trap.clone();
        assert_eq!(state(&f.service, &f.settings), (true, None));
        let miss = before(
            &f.settings,
            harness,
            harness.traits().shell_tool,
            Some("echo hi"),
        );
        allow(peer(&f, miss, None).unwrap().0, &g);
        assert_eq!(state(&f.service, &f.settings), (false, None));
        let (_dir, scratch, settings) = release(f);
        let call = before(&settings, harness, harness.traits().edit_tools[0], None);
        allow(private(&scratch, &settings, call).0, &g);
        assert!(!trap.with_extension("called").exists());
    }
}

#[path = "history/resting.rs"]
mod resting;
