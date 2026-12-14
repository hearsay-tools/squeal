use super::*;
use crate::receipts::Private;

fn call<T>(
    scratch: &Scratch,
    settings: &Settings,
    hook: &Hook,
    run: impl FnOnce(&mut hooks::Call<'_>) -> Result<T, Refusal>,
) -> Result<T, Refusal> {
    let mut private = Private::<hooks::Continuation>::open(scratch, &settings.root, end()).unwrap();
    let result = private.with_call(settings, hook, None, run);
    private.close().unwrap();
    result
}

#[test]
#[ignore = "requires paired Node executables"]
fn private_hold_requires_an_active_pair_at_commit() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    for (green, invalid) in [(false, true), (false, false), (true, false)] {
        let mut c = if green {
            recorded("import test from 'node:test';test('green',()=>{});")
        } else {
            let c = live(Harness::ClaudeCode, 0, RED);
            c.handoff(hooks::now().unwrap());
            c
        };
        let mut hook = c.hook();
        let settings = c.f.settings.clone();
        let scratch = c.f.service.scratch.clone();
        let _dir = std::mem::replace(&mut c.f._tmp, tempfile::tempdir().unwrap());
        drop(c);
        let Action::Prepare(p) = &mut hook.action else {
            unreachable!()
        };
        p.generation = None;
        let (consumer, state) = call(&scratch, &settings, &hook, |ctx| {
            let (consumer, _) = ctx.pins.clone().unwrap();
            let stamp =
                writer::snapshot(ctx.scratch, StoreKind::Main, |tx| consumer.turn_stamp(tx))
                    .unwrap()
                    .stamp(None);
            let (state, _) =
                hooks::observations::record(ctx, &hook, &stamp, Clock::slow(&hook)?, || true)?;
            Ok((consumer, state))
        })
        .unwrap();
        let first = call(&scratch, &settings, &hook, |ctx| {
            ctx.history_slow(&hook, state, || true, || panic!("early hold"))
        })
        .unwrap();
        let SlowStep::Tree(probe, _) = first else {
            panic!("expected Git outside ownership")
        };
        let state = probe.complete(None).unwrap();
        let result = call(&scratch, &settings, &hook, |ctx| {
            ctx.history_slow(&hook, state, || true, move || !invalid)
        });
        if invalid {
            assert!(result.is_err());
        } else if green {
            let SlowStep::Done(reply) = result.unwrap() else {
                panic!("expected silent completion")
            };
            silent(reply);
        } else {
            assert!(matches!(
                result.unwrap(),
                SlowStep::Done(Reply::Answer {
                    answer: Answer::Block(_),
                    ..
                })
            ));
        }
        let turn = writer::snapshot(&scratch, StoreKind::Main, |tx| consumer.turn(tx)).unwrap();
        assert_eq!(turn.holds, i64::from(!green && !invalid));
        assert_eq!(turn.idle.is_some(), green || invalid);
    }
}
