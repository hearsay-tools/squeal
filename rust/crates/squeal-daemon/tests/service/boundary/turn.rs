use super::*;
use crate::service::hooks::drive::{Applied, immediate};
use settlement::Action::{CountHold, End, Leaving};

fn idle(f: &Fixture, id: &str, hook: &Hook) {
    f.service
        .event(&f.settings.root, id, hook, end(), |ctx, _| {
            let idle = squeal_hooks::stop::Idle {
                owed: Default::default(),
                revision: None,
                new_test_files: false,
                handoff_ms: Some(3),
            };
            for action in [
                CountHold { holds: 0 },
                End {
                    idle,
                    at_revision: None,
                },
                Leaving(Some(3)),
            ] {
                assert_eq!(immediate(ctx, action, |_| Ok(true))?, Applied::Done);
            }
            Ok(Miss)
        })
        .unwrap();
}

fn check(f: &Fixture, id: &str, hook: &Hook, turn: u64, active: bool) {
    f.service
        .event(&f.settings.root, id, hook, end(), |ctx, _| {
            let (c, p) = ctx.pins.as_ref().unwrap();
            assert_eq!(p.turn(), turn);
            writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                let state = c.turn(tx)?;
                assert_eq!(state.holds, 0);
                assert_eq!(state.idle.is_none(), active);
                assert_eq!(c.read(tx, Slot::Leaving)?.stored().is_none(), active);
                Ok(())
            })
            .unwrap();
            Ok(Miss)
        })
        .unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn paid_opencode_prompt_resets_holds_but_takes_idle_only_on_acceptance_or_quiet() {
    let (f, id) = live();
    let h = Harness::OpenCode;
    let first = event(
        h,
        "child",
        None,
        Event::After {
            tool: "read".into(),
            primer: true,
        },
    );
    let Reply::Answer {
        generation: Some(g),
        report: Some(r),
        answer:
            Answer::Delta {
                text: Some(text),
                primer: Some(Some(_)),
                stop_wait_ms: Some(_),
            },
    } = call(&f, &id, first.clone()).unwrap()
    else {
        panic!("late after")
    };
    assert!(
        text.as_str().unwrap().contains(
            "Known failures: 0; all 1 test file is current (run on the files as they are now)."
        ),
        "{text:?}"
    );
    vote(&f, &id, &first, r, true);
    let prompt = event(
        h,
        "child",
        Some(g.clone()),
        Event::Prompt { interactive: true },
    );
    idle(&f, &id, &prompt);
    run(&f, &id, FAIL);
    for (turn, accepted) in [(1, false), (2, true)] {
        let Reply::Answer {
            generation: Some(got),
            report: Some(r),
            answer:
                Answer::Delta {
                    text: Some(text),
                    primer: Some(Some(_)),
                    stop_wait_ms: Some(_),
                },
        } = call(&f, &id, prompt.clone()).unwrap()
        else {
            panic!("paid prompt")
        };
        assert!(got == g && text.as_str().unwrap().contains("PASS -> FAIL"));
        check(&f, &id, &prompt, turn, false);
        vote(&f, &id, &prompt, r, accepted);
        check(&f, &id, &prompt, turn + u64::from(accepted), accepted);
    }
    idle(&f, &id, &prompt);
    assert!(matches!(
        call(&f, &id, prompt.clone()).unwrap(),
        Reply::Answer {
            report: None,
            answer: Answer::Delta {
                text: None,
                primer: Some(Some(_)),
                stop_wait_ms: Some(_)
            },
            ..
        }
    ));
    check(&f, &id, &prompt, 5, true);
    let next = event(
        h,
        "child",
        Some(g),
        Event::After {
            tool: "edit".into(),
            primer: false,
        },
    );
    assert!(matches!(
        call(&f, &id, next).unwrap(),
        Reply::Answer {
            report: None,
            answer: Answer::Delta {
                text: None,
                primer: None,
                stop_wait_ms: None
            },
            ..
        }
    ));
}
