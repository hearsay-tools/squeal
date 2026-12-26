//! Exercise the registry's typed callback, not event decisions or wire policy.
use super::*;
use crate::{
    hook_registration::{self, Inputs},
    lifecycle::Open,
    settlement,
};
use squeal_hooks::Reply::Miss;

fn in_turn(ctx: &mut hooks::Live<'_>, event: &Hook, between: impl FnOnce()) -> Result<(), Refusal> {
    let hook = Hook {
        harness: event.harness,
        agent: event.agent.clone(),
        session: event.session.clone(),
        action: Lifecycle::Open {
            origin: Origin::InTurn { primed: false },
            process: None,
        },
    };
    let inputs = Inputs {
        scratch: ctx.scratch,
        env: ctx.env,
        presence: ctx.presence()?,
    };
    between();
    let opened = hook_registration::open(
        ctx.owner,
        &mut ctx.fence,
        Open::Request(&hook),
        hook.harness,
        None,
        hooks::now()?,
        inputs,
        ctx.deadline,
    )?
    .unwrap();
    assert!(!opened.kept);
    ctx.adopt(opened.consumer)
}

#[test]
fn restore_checks_harness_generation_and_turn_and_never_redirects() {
    let f = Fixture::new();
    let s = &f.service;
    let old = open(s, &f.settings);
    let g = open(s, &f.settings);
    let id = f.register();
    let root = &f.settings.root;
    let mut wrong = prepare("main", Some(g.clone()));
    wrong.harness = Harness::Codex;
    for hook in [wrong, prepare("main", Some(old))] {
        assert_eq!(
            s.event(root, &id, &hook, end(), |_, _| panic!("not authorized")),
            Err(Refusal::Conflict)
        );
    }
    let hook = prepare("main", None);
    s.event(root, &id, &hook, end(), |ctx, _| {
        let (c, _) = ctx.pins.as_ref().unwrap();
        assert!(c.generation() == &g);
        assert_eq!(ctx.end_child(), Err(Refusal::Invalid));
        let (c, p) = ctx.pins.as_ref().unwrap();
        let next = ctx
            .book
            .immediate(p, c, settlement::Action::Prompt, ctx.deadline, |_| Ok(true))
            .unwrap();
        assert_eq!(ctx.recheck(), Err(Refusal::Conflict));
        ctx.advance(next)?;
        Ok(Miss)
    })
    .unwrap();
    let result = s.event(root, &id, &hook, end(), |ctx, _| {
        let (c, p) = ctx.pins.as_ref().unwrap();
        assert_eq!(p.turn(), 1);
        assert!(c.generation() == &g);
        assert!(open(s, &f.settings) != g);
        assert!(matches!(
            ctx.book.synchronize(p, end(), |_| Ok(())),
            Err(receipts::Error::Stale)
        ));
        Ok(Miss)
    });
    assert_eq!(result, Err(Refusal::Conflict));
}

#[test]
fn missing_open_adopts_only_own_commit_and_never_a_raced_keep() {
    let f = Fixture::new();
    let s = &f.service;
    let id = f.register();
    let hook = prepare("main", None);
    let root = &f.settings.root;
    let missed = s.event(root, &id, &hook, end(), |ctx, h| {
        assert!(ctx.pins.is_none());
        in_turn(ctx, h, || {
            open(s, &f.settings);
        })?;
        Ok(Miss)
    });
    assert_eq!(missed, Err(Refusal::Conflict));
    // Another session is genuinely absent, so the new registration is ours.
    let mut other = hook;
    other.session = "other".into();
    s.event(root, &id, &other, end(), |ctx, h| {
        assert!(ctx.pins.is_none());
        in_turn(ctx, h, || {})?;
        assert!(ctx.pins.is_some());
        Ok(Miss)
    })
    .unwrap();
}

#[test]
fn child_departure_requires_current_turn_at_revocation_and_preserves_main() {
    let f = Fixture::new();
    let s = &f.service;
    let main = open(s, &f.settings);
    let id = f.register();
    let root = &f.settings.root;
    let child = prepare("child", None);
    s.event(root, &id, &child, end(), |ctx, h| {
        in_turn(ctx, h, || {})?;
        let (c, p) = ctx.pins.as_ref().unwrap();
        let next = ctx
            .book
            .immediate(p, c, settlement::Action::Prompt, ctx.deadline, |_| Ok(true))
            .unwrap();
        // Bypass the cheap Live precheck. Even then the gate must compare
        // the invoking turn while removing the slot, not only the generation.
        assert_eq!(
            ctx.owner.end_child(
                root,
                c,
                h.harness,
                hooks::now()?,
                &mut ctx.fence,
                ctx.deadline
            ),
            Err(Refusal::Conflict)
        );
        assert!(ctx.book.current(&next).is_ok());
        Err(Refusal::Conflict)
    })
    .unwrap_err();
    s.event(root, &id, &child, end(), |ctx, _| {
        let (c, p) = ctx.pins.as_ref().unwrap().clone();
        ctx.end_child()?;
        assert!(ctx.pins.is_none());
        assert_eq!(ctx.book.current(&p), Err(receipts::Error::Stale));
        writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
            assert!(c.key().resolve(tx)?.is_none());
            Ok(())
        })
        .unwrap();
        Ok(Miss)
    })
    .unwrap();
    s.event(root, &id, &prepare("main", Some(main)), end(), |_, _| {
        Ok(Miss)
    })
    .unwrap();
}

#[test]
fn unregister_shutdown_and_supervisor_close_every_writer_to_a_paused_driver() {
    for mode in ["unregister", "shutdown", "idle"] {
        let f = Fixture::new();
        let s = &f.service;
        let root = &f.settings.root;
        open(s, &f.settings);
        let release = (mode == "idle").then(|| f.stall());
        let id = f.register();
        let result = s.event(root, &id, &prepare("main", None), end(), |ctx, _| {
            let (_, p) = ctx.pins.as_ref().unwrap();
            let lease = ctx.book.reserve(p, ctx.deadline).unwrap();
            match mode {
                "unregister" => {
                    s.unregister(root, &id, end())?;
                    assert_ne!(id, f.register());
                }
                "shutdown" => {
                    s.dispatch(Request::Shutdown, end())?;
                }
                _ => {
                    s.tick(Instant::now() + Duration::from_secs(1801));
                    release.unwrap().send(()).unwrap();
                }
            }
            for k in StoreKind::ALL {
                assert!(
                    matches!(
                        ctx.book.submit(&lease, k, |_| Ok(())),
                        Err(receipts::Error::Stale)
                    ),
                    "{mode}"
                );
            }
            Ok(Miss)
        });
        assert!(result.is_err());
    }
}

#[path = "before.rs"]
mod before;
#[path = "boundary.rs"]
mod boundary;
#[path = "clock.rs"]
mod clock;
#[path = "control.rs"]
mod control;
#[path = "fast.rs"]
mod fast;
#[path = "idle.rs"]
mod idle;
#[path = "slow.rs"]
mod slow;

/// The same settings in another terminal (032-986).
fn elsewhere(f: &Fixture) -> Settings {
    let mut settings = f.settings.clone();
    settings.env.insert("TERM_SESSION_ID".into(), "2".into());
    settings
}

fn native_hook(
    f: &Fixture,
    hook: &Hook,
    op: crate::socket::native::Operation,
) -> Result<(crate::socket::native::Route, squeal_hooks::Reply), Refusal> {
    native_from(f, &f.settings, hook, op)
}

fn native_from(
    f: &Fixture,
    settings: &Settings,
    hook: &Hook,
    op: crate::socket::native::Operation,
) -> Result<(crate::socket::native::Route, squeal_hooks::Reply), Refusal> {
    use crate::socket::native::Reply;
    let value = f.service.dispatch(
        Request::Native {
            settings: settings.clone(),
            hook: hook.clone(),
            op: op.clone(),
        },
        end(),
    )?;
    let Reply::Hook { route, reply } = Reply::decode(&op, hook, &value)? else {
        panic!("not a hook reply")
    };
    Ok((route, reply))
}

#[path = "peer_probe.rs"]
mod peer_probe;
