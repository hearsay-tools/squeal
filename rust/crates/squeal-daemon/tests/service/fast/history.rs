//! The real inactive-root owners. No engine, fabricated Presence or wire extension.
use super::*;
use crate::{
    consumers::{Key, Turn},
    receipts::Private,
    service::{HistoryAccess, HistoryRequest},
    socket::native::{Operation, Prior, Reply as Native},
};
use std::ops::ControlFlow::{Break, Continue};

fn key(f: &Fixture, h: &Hook) -> Key {
    let wt = squeal_store::layout::worktree_id_of_real_path(f.settings.root.to_str().unwrap());
    Key::new(&wt, "s", h.agent.as_str().unwrap()).unwrap()
}

pub(super) fn prior(f: &Fixture, h: &Hook) -> Prior {
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        let c = key(f, h).resolve(tx)?.unwrap();
        Ok(Prior::Expected(c.turn_stamp(tx)?.stamp(c.leave_stamp(tx)?)))
    })
    .unwrap()
}
pub(super) fn leave(ctx: &mut hooks::Live<'_>, hook: &Hook) -> Result<Native, Refusal> {
    let Native::Prelude {
        stamp: Some(expected),
        ..
    } = ctx.prelude(hook, &Operation::Preflight, false)?
    else {
        panic!("expected a registered child")
    };
    ctx.prelude(
        hook,
        &Operation::Leave {
            engine: None,
            expected,
        },
        false,
    )
}
fn turn(f: &Fixture, h: &Hook) -> Option<Turn> {
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        key(f, h).resolve(tx)?.map(|c| c.turn(tx)).transpose()
    })
    .unwrap()
}

pub(super) fn peer<T>(
    f: &Fixture,
    h: &Hook,
    run: impl FnOnce(&mut hooks::Live<'_>) -> Result<T, Refusal>,
) -> Result<T, Refusal> {
    let mut result = None;
    HistoryAccess(&f.service).admit(
        &f.settings,
        h,
        HistoryRequest::Prepare(None),
        end(),
        |access| {
            result = Some(run(access.call()?)?);
            Ok(object! {})
        },
    )?;
    Ok(result.unwrap())
}

fn main(active: bool) -> Hook {
    let mut h = stop(
        "main",
        Event::Stop {
            active,
            guarded: false,
        },
    );
    h.harness = Harness::Codex;
    h
}

// Registration only needs the identity. Start the event once, after seeding,
// and keep this exact Prepare through any pause and reentry.
fn first_entry(mut seed: Hook) -> Hook {
    let Action::Prepare(p) = &mut seed.action else {
        unreachable!()
    };
    p.started_ms = hooks::now().unwrap();
    seed
}

fn registered(h: &Hook) -> Fixture {
    let f = Fixture::new();
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"stop":{"waitMs":1500}}"#,
    )
    .unwrap();
    peer(&f, h, |ctx| in_turn(ctx, h, || {})).unwrap();
    assert!(turn(&f, h).unwrap().idle.is_none());
    f
}
pub(super) fn write(f: &Fixture, sql: &str) {
    let sql = sql.replace("@id", &key(f, &main(false)).identity().worktree_id);
    let mut ticket = f.service.writers[0]
        .submit(Job::new("history", Priority::Edit, move |tx| {
            tx.execute_batch(&sql)
        }))
        .unwrap();
    wait(|| match ticket.poll() {
        None => false,
        Some(writer::Completion::Committed(())) => true,
        _ => panic!("fixture write"),
    });
}
pub(super) fn stopped(f: &Fixture) {
    write(
        f,
        r#"INSERT INTO meta VALUES('daemon-stopped:@id','{"at":5,"tree":null,"untilStart":true}');"#,
    );
}
fn silent(reply: Reply) {
    assert!(
        matches!(
            reply,
            Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            }
        ),
        "{:?}",
        reply.encode()
    );
}

#[test]
fn quiet_history_ends_without_ensure() {
    let h = main(true);
    let f = registered(&h);
    let expected = prior(&f, &h);
    let h = first_entry(h);
    let reply = peer(&f, &h, |ctx| ctx.historical_fast(&h, &expected)).unwrap();
    silent(reply.break_value().unwrap());
    assert!(turn(&f, &h).unwrap().idle.is_some());
}

#[test]
fn ordinary_history_refuses_launch_eligible_without_consuming_the_turn() {
    let h = main(false);
    let f = registered(&h);
    let expected = prior(&f, &h);
    let h = first_entry(h);
    assert!(matches!(
        peer(&f, &h, |ctx| ctx.historical_fast(&h, &expected)),
        Err(Refusal::Unavailable)
    ));
    assert!(prior(&f, &h) == expected);
    assert!(turn(&f, &h).unwrap().idle.is_none());
}

const PENDING: &str =
    "INSERT INTO main.test_file_keys VALUES('@id','app','x.test.mjs','K',0,'queued');";

#[test]
fn requested_stop_delay_is_effect_free_and_rechecks_the_durable_turn() {
    let h = main(false);
    let f = registered(&h);
    stopped(&f);
    write(&f, PENDING);
    let stamp = prior(&f, &h);
    let h = first_entry(h);
    let submitted = f.service.writers[0].stats().submitted;
    let Continue(wait) = peer(&f, &h, |ctx| ctx.historical_fast(&h, &stamp)).unwrap() else {
        panic!("expected delay")
    };
    assert!(matches!(wait.delay_ms(), Some(1..=100)));
    assert_eq!(submitted, f.service.writers[0].stats().submitted);
    let resume = wait.outside().unwrap();
    peer(&f, &h, |ctx| {
        let (c, p) = ctx.pins.as_ref().unwrap();
        let next = ctx
            .book
            .immediate(p, c, settlement::Action::Prompt, end(), |_| Ok(true))
            .unwrap();
        ctx.advance(next)
    })
    .unwrap();
    assert!(matches!(
        peer(&f, &h, |ctx| resume.reenter(ctx, &h)),
        Err(Refusal::Conflict)
    ));
    assert!(turn(&f, &h).unwrap().idle.is_none());
}

#[test]
fn child_mark_is_never_reissued_across_a_delay_and_fork_skips_launch() {
    let child = stop(
        "child",
        Event::SubagentStop {
            fork: false,
            active: true,
        },
    );
    let f = registered(&child);
    stopped(&f);
    write(&f, PENDING);
    let child = first_entry(child);
    let Native::Prelude {
        stamp: Some(stamp), ..
    } = peer(&f, &child, |ctx| leave(ctx, &child)).unwrap()
    else {
        panic!()
    };
    let at = stamp.leave.as_ref().unwrap().at;
    let expected = Prior::Expected(stamp);
    let Continue(wait) = peer(&f, &child, |ctx| ctx.historical_fast(&child, &expected)).unwrap()
    else {
        panic!("expected delay")
    };
    assert!(prior(&f, &child) == expected);
    let resume = wait.outside().unwrap();
    peer(&f, &child, |ctx| {
        let (c, p) = ctx.pins.as_ref().unwrap();
        let (next, _) = ctx
            .book
            .mark_leaving(p, c, at, end(), |_| Ok(true))
            .unwrap();
        ctx.advance(next)
    })
    .unwrap();
    let replacement = prior(&f, &child);
    assert!(replacement != expected);
    assert!(matches!(
        peer(&f, &child, |ctx| resume.reenter(ctx, &child)),
        Err(Refusal::Conflict)
    ));
    assert!(prior(&f, &child) == replacement);
    write(&f, "DELETE FROM meta WHERE key='daemon-stopped:@id'");
    let fork = stop(
        "child",
        Event::SubagentStop {
            fork: true,
            active: false,
        },
    );
    let Prior::Expected(mut expected) = replacement else {
        panic!()
    };
    expected.leave = None;
    let Break(reply) = peer(&f, &fork, |ctx| {
        ctx.historical_fast(&fork, &Prior::Expected(expected))
    })
    .unwrap() else {
        panic!()
    };
    silent(reply);
    assert!(turn(&f, &fork).is_none());
}

fn clean_private(h: &Hook) -> (tempfile::TempDir, Scratch, Settings, Key, Prior) {
    let mut f = Fixture::new();
    let root = &f.settings.root;
    fs::write(
        root.join("squeal.config.json"),
        r#"{"checks":[{"name":"suite","runner":"vitest","at":"stop"}]}"#,
    )
    .unwrap();
    repo::git(root, &["add", "squeal.config.json"]);
    repo::git(
        root,
        &[
            "-c",
            "user.email=t@example.org",
            "-c",
            "user.name=T",
            "commit",
            "-qm",
            "policy",
        ],
    );
    peer(&f, h, |ctx| in_turn(ctx, h, || {})).unwrap();
    write(&f, PENDING);
    let key = key(&f, h);
    let stamp = prior(&f, h);
    let scratch = f.service.scratch.clone();
    let settings = f.settings.clone();
    let dir = std::mem::replace(&mut f._tmp, tempfile::tempdir().unwrap());
    drop(f);
    (dir, scratch, settings, key, stamp)
}

#[test]
fn expired_private_stop_cannot_probe_or_end_the_turn() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let mut h = main(true);
    let (_dir, scratch, settings, key, stamp) = clean_private(&h);
    let mut owner = Private::<hooks::Continuation>::open(&scratch, &settings.root, end()).unwrap();
    let Action::Prepare(p) = &mut h.action else {
        unreachable!()
    };
    p.started_ms = hooks::now().unwrap() - 2_000;
    let result = owner.with_call(&settings, &h, None, |ctx| {
        let result = ctx.historical_fast(&h, &stamp);
        assert!(ctx.deadline <= Instant::now());
        result
    });
    assert!(matches!(result, Err(Refusal::Unavailable)));
    owner.close().unwrap();
    writer::snapshot(&scratch, StoreKind::Main, |tx| {
        let c = key.resolve(tx)?.unwrap();
        assert!(Prior::Expected(c.turn_stamp(tx)?.stamp(c.leave_stamp(tx)?)) == stamp);
        assert!(c.turn(tx)?.idle.is_none());
        Ok(())
    })
    .unwrap();
}

#[test]
fn private_clean_head_after_close_preserves_original_budget_and_handoff() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let seed = main(true);
    let (_dir, scratch, settings, key, stamp) = clean_private(&seed);
    let open = || Private::<hooks::Continuation>::open(&scratch, &settings.root, end()).unwrap();
    let mut owner = open();
    let h = first_entry(seed);
    let (pause, by) = owner
        .with_call(&settings, &h, None, |ctx| {
            let Continue(pause) = ctx.historical_fast(&h, &stamp)? else {
                panic!("expected ReadTree")
            };
            assert!(ctx.deadline <= Instant::now() + Duration::from_secs(2));
            Ok((pause, ctx.deadline))
        })
        .unwrap();
    owner.close().unwrap();
    assert_eq!(pause.delay_ms(), None);
    let resume = pause.outside().unwrap();
    let mut owner = open();
    let reply = owner
        .with_call(&settings, &h, None, |ctx| {
            assert!(ctx.deadline > by);
            let Break(reply) = resume.reenter(ctx, &h)? else {
                panic!("unexpected second probe")
            };
            assert_eq!(by, ctx.deadline);
            Ok(reply)
        })
        .unwrap();
    owner.close().unwrap();
    silent(reply);
    let turn = writer::snapshot(&scratch, StoreKind::Main, |tx| {
        key.resolve(tx)?.unwrap().turn(tx)
    })
    .unwrap();
    let idle = turn.idle.unwrap();
    assert_eq!(turn.holds, 0);
    assert!(idle.handoff_at.is_some());
    assert!(idle.keys.unwrap() == [("app\0x.test.mjs".into(), Some("K".into()))]);
}

#[path = "first_dispatch.rs"]
mod first_dispatch;
#[path = "first_recorded.rs"]
mod first_recorded;
#[path = "peer_fast.rs"]
mod peer_fast;
