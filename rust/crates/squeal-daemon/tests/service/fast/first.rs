use super::*;
use squeal_hooks::WaitId;

const GATED: &str = r#"import test from 'node:test';
import {existsSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {setTimeout} from 'node:timers/promises';
test('arrived',async()=>{
 const dir=tmpdir();writeFileSync(dir+'/starts','');
 const end=Date.now()+15000;
 while(!existsSync(dir+'/go')){if(Date.now()>end)throw Error('test gate');await setTimeout(10)}
 throw Error('failed');
});"#;

fn gated() -> Case {
    let c = Case::start(
        Harness::ClaudeCode,
        r#""baseline":{"onStart":"lookup-then-run-missing"},"stop":{"waitMs":10000}"#,
        GATED,
    );
    let h = c.handle();
    wait(|| h.temp().join("starts").exists());
    c
}

fn pending(reply: Reply) -> WaitId {
    let Reply::Pending {
        wait,
        retry_ms: 1..=100,
    } = reply
    else {
        panic!("{:?}", reply.encode())
    };
    wait
}

fn control(action: Action) -> Hook {
    let mut hook = prepare("main", None);
    hook.action = action;
    hook
}

#[test]
#[ignore = "requires paired Node executables"]
fn failure_during_first_stop_grace_is_in_the_one_registration_header() {
    let c = gated();
    let h = c.handle();
    let token = pending(c.main(false));
    assert!(c.turn("main").is_none());
    fs::write(h.temp().join("go"), "").unwrap();
    wait(|| h.last().is_ok_and(|o| o.notifications > 0 && !o.running));
    let reply = c.poll(token);
    let Reply::Answer {
        answer: Answer::Context(text),
        generation: Some(g),
        report: None,
    } = reply
    else {
        panic!("{:?}", reply.encode())
    };
    assert!(text.as_str().unwrap().contains("arrived"));
    assert!(c.turn("main").unwrap().0.idle.is_none());
    assert!(matches!(
        c.main(false),
        Reply::Answer {
            answer: Answer::Silent,
            report: None,
            generation: Some(same),
        } if g == same
    ));
}

#[test]
#[ignore = "requires paired Node executables"]
fn capped_grace_uses_original_entry_and_failure_after_timeout_is_still_owed() {
    let c = gated();
    let h = c.handle();
    let mut hook = stop(
        "main",
        Event::Stop {
            active: false,
            guarded: false,
        },
    );
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    // Enter 900 ms into a 1500 ms capped wait. Do not restart either clock.
    p.started_ms -= 900;
    let token = pending(c.request(hook));
    assert!(c.turn("main").is_none());
    thread::sleep(Duration::from_millis(615));
    let reply = c.poll(token);
    assert!(matches!(
        reply,
        Reply::Answer {
            answer: Answer::Silent,
            generation: Some(_),
            report: None
        }
    ));
    assert!(c.turn("main").unwrap().0.idle.is_some());
    fs::write(h.temp().join("go"), "").unwrap();
    wait(|| h.last().is_ok_and(|o| o.notifications > 0 && !o.running));
    for accepted in [false, true] {
        let Reply::Answer {
            answer: Answer::Context(text),
            report: Some(id),
            ..
        } = c.main(false)
        else {
            panic!("expected unpaid delta")
        };
        assert!(text.as_str().unwrap().contains("arrived"));
        c.vote("main", id, accepted);
    }
    assert!(matches!(
        c.main(false),
        Reply::Answer {
            answer: Answer::Silent,
            report: None,
            ..
        }
    ));
}

#[test]
#[ignore = "requires paired Node executables"]
fn no_pending_registers_and_ends_on_entry() {
    let c = Case::new(Harness::ClaudeCode, r#""stop":{"waitMs":1500}"#, RED);
    assert!(matches!(
        c.main(false),
        Reply::Answer {
            generation: Some(_),
            answer: Answer::Silent,
            report: None
        }
    ));
    assert!(c.turn("main").unwrap().0.idle.is_some());
}

#[test]
#[ignore = "requires paired Node executables"]
fn absence_wait_rotates_and_only_the_same_caller_can_cancel_it() {
    let c = gated();
    let first = pending(c.main(false));
    assert_eq!(c.refused(delayed(false)), Refusal::Busy);
    let mut foreign = control(Action::Cancel(first.clone()));
    foreign.session = "other".into();
    assert_eq!(c.refused(foreign), Refusal::Conflict);
    let mut foreign = control(Action::Poll(first.clone()));
    foreign.harness = Harness::Codex;
    assert!(matches!(call(&c.f, &c.id, foreign), Err(Refusal::Conflict)));
    let second = pending(c.poll(first.clone()));
    assert!(first != second);
    assert_eq!(c.refused(control(Action::Cancel(first))), Refusal::Conflict);
    assert!(
        matches!(c.request(control(Action::Cancel(second.clone()))), Reply::Cancelled(token) if token == second)
    );
    assert_eq!(c.refused(control(Action::Poll(second))), Refusal::Conflict);
    fs::write(c.handle().temp().join("go"), "").unwrap();
    assert!(c.turn("main").is_none());
}

#[test]
#[ignore = "requires paired Node executables"]
fn another_registration_and_aba_both_refuse_the_absence_poll() {
    let c = gated();
    let token = pending(c.main(false));
    let poll = control(Action::Poll(token));
    let g = c.open("main");
    assert_eq!(c.refused(poll.clone()), Refusal::Conflict);
    let next = c.open("main");
    assert!(g != next);
    assert_eq!(c.refused(poll.clone()), Refusal::Conflict);
    c.f.service
        .event(
            &c.f.settings.root,
            &c.id,
            &prepare("main", Some(next.clone())),
            end(),
            |ctx, _| {
                let (pin, _) = ctx.pins.as_ref().unwrap();
                writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                    assert!(pin.read(tx, Slot::RegistrationOwed)?.stored().is_some());
                    Ok(())
                })
                .unwrap();
                Ok(Miss)
            },
        )
        .unwrap();
    c.f.service
        .dispatch(
            Request::HookLifecycle {
                root: c.f.settings.root.clone(),
                hook: Hook {
                    harness: c.who,
                    session: "s".into(),
                    agent: "main".into(),
                    action: Lifecycle::EndSession {
                        generation: Some(next),
                    },
                },
            },
            end(),
        )
        .unwrap();
    assert!(c.turn("main").is_none());
    assert_eq!(c.refused(poll), Refusal::Conflict);
    fs::write(c.handle().temp().join("go"), "").unwrap();
    assert!(c.turn("main").is_none());
}

#[test]
#[ignore = "requires paired Node executables"]
fn running_required_group_is_not_a_fast_lane() {
    let config = format!(r#"{REQUIRED},"stop":{{"waitMs":1500}}"#);
    let c = Case::new(Harness::ClaudeCode, &config, GATED);
    let h = c.handle();
    h.request_groups(&["suite"], end()).unwrap();
    wait(|| h.temp().join("starts").exists());
    let reply = c.main(false);
    fs::write(h.temp().join("go"), "").unwrap();
    assert!(matches!(
        reply,
        Reply::Answer {
            generation: Some(_),
            report: None,
            ..
        }
    ));
}

#[test]
#[ignore = "requires paired Node executables"]
fn expired_wait_cannot_open_or_prevent_a_new_wait() {
    let c = gated();
    let first = pending(c.request(delayed(false)));
    thread::sleep(Duration::from_millis(1460));
    assert_eq!(c.refused(control(Action::Poll(first))), Refusal::Conflict);
    let next = pending(c.main(false));
    assert!(matches!(
        c.request(control(Action::Cancel(next))),
        Reply::Cancelled(_)
    ));
    fs::write(c.handle().temp().join("go"), "").unwrap();
    assert!(c.turn("main").is_none());
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_parked_child_rejects_an_equal_ms_replacement_mark() {
    let c = gated();
    c.editor("child");
    let token = pending(c.child(false, false));
    let at = c.turn("child").unwrap().1.unwrap();
    c.act("child", settlement::Action::Leaving(Some(at)));
    fs::write(c.handle().temp().join("go"), "").unwrap();
    let mut h = prepare("child", None);
    h.action = Action::Poll(token);
    assert_eq!(c.refused(h), Refusal::Conflict);
    let (turn, mark) = c.turn("child").unwrap();
    assert!(turn.idle.is_some());
    assert_eq!(mark, Some(at));
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_durable_aba_without_a_service_epoch_change_invalidates_the_first_poll() {
    use crate::consumers::{Facts, open_at_stop};
    let c = gated();
    let token = pending(c.main(false));
    let wt = squeal_store::layout::worktree_id_of_real_path(c.f.settings.root.to_str().unwrap());
    let key = Key::new(&wt, "s", "main").unwrap();
    // Bypass the service epoch, so only the original durable absence detects this.
    let mut ticket = c.f.service.writers[0]
        .submit(Job::new("aba", Priority::Edit, move |tx| {
            let pin = open_at_stop(tx, &key, &Facts::new(77, Harness::ClaudeCode))?.unwrap();
            assert!(pin.end(tx, 77)?);
            Ok(())
        }))
        .unwrap();
    wait(|| match ticket.poll() {
        None => false,
        Some(writer::Completion::Committed(())) => true,
        _ => panic!("failed to replace the absent consumer"),
    });
    let h = c.handle();
    fs::write(h.temp().join("go"), "").unwrap();
    wait(|| h.last().is_ok_and(|o| o.notifications > 0 && !o.running));
    assert_eq!(c.refused(control(Action::Poll(token))), Refusal::Conflict);
    assert!(c.turn("main").is_none());
}
