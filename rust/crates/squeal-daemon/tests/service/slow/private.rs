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
fn private_terminal_burn_and_hold_are_one_effect() {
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
        let clock = observer_time::Entry::capture()
            .unwrap()
            .start(p.started_ms)
            .unwrap();
        let (consumer, state, issue, original) = call(&scratch, &settings, &hook, |ctx| {
            let (consumer, pin) = ctx.pins.clone().unwrap();
            let turn = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| consumer.turn_stamp(tx))
                .unwrap();
            let (seed, original) = ctx.slow_private_seed(&hook, &clock, &turn)?;
            let guard = ctx.main_guard()?;
            let (next, issued) = ctx
                .book
                .record_wait_issue(
                    &pin,
                    &turn,
                    original.sample().unwrap(),
                    ctx.deadline,
                    move |tx| guard.revalidate(tx),
                )
                .unwrap();
            ctx.advance(next)?;
            Ok((
                consumer,
                seed.recorded(issued.stamp.clone()),
                issued,
                original,
            ))
        })
        .unwrap();
        let first = call(&scratch, &settings, &hook, |ctx| {
            ctx.history_slow(&hook, state, || true, Some(&mut || panic!("early burn")))
        })
        .unwrap();
        let SlowStep::Tree(probe, _) = first else {
            panic!("expected Git outside ownership")
        };
        let state = probe.complete(None).unwrap();
        let mut issue = Some(issue);
        let result = call(&scratch, &settings, &hook, |ctx| {
            ctx.history_slow(
                &hook,
                state,
                || true,
                Some(&mut || {
                    let mut b = original.sample().unwrap();
                    b.digest[0] += u8::from(invalid);
                    Ok((b, issue.take().unwrap()))
                }),
            )
        });
        assert!(issue.is_none());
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
        let (turn, slots) = writer::snapshot(&scratch, StoreKind::Main, |tx| {
            Ok((
                consumer.turn(tx)?,
                tx.query_row(
                    "SELECT count(*) FROM meta WHERE key GLOB 'dev.observer:*'",
                    [],
                    |row| row.get::<_, i64>(0),
                )?,
            ))
        })
        .unwrap();
        assert_eq!(slots, i64::from(invalid));
        assert_eq!(turn.holds, i64::from(!green && !invalid));
        assert_eq!(turn.idle.is_some(), green || invalid);
    }
}
