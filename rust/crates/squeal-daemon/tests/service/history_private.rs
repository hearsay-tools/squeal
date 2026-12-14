use super::*;
use crate::{hook_presence::Decision, receipts::Private, service::hooks::Continuation};
use squeal_presence::{DaemonView, Down};

// Release the real service guard and all three writers before taking private authority.
pub(super) fn offline() -> (tempfile::TempDir, Scratch, Settings, Generation) {
    let tmp = tempfile::tempdir().unwrap();
    let mut f = Fixture::new();
    let g = open(&f.service, &f.settings);
    let dir = std::mem::replace(&mut f._tmp, tmp);
    (dir, f.service.scratch.clone(), f.settings.clone(), g)
}

pub(super) fn assert_history(ctx: &mut hooks::Live<'_>) {
    assert!(matches!(ctx.engine(), Err(Refusal::Unavailable)));
    assert_eq!(ctx.history_presence().unwrap().decision(), Decision::Open);
    let shown = ctx.presence().unwrap();
    assert_eq!(shown.header, DaemonView::Down(Down::default()));
    assert!(shown.edit_down.is_none());
    assert!(!shown.scanned && shown.started.is_none());
}

#[test]
fn private_uses_the_same_book_and_original_deadline_for_a_guarded_turn() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let (_tmp, scratch, settings, g) = offline();
    let by = end();
    let mut private = Private::<Continuation>::open(&scratch, &settings.root, by).unwrap();
    let hook = prepare("main", Some(g));
    let (c, p, stamp, temp) = private
        .with_call(&settings, &hook, None, |ctx| {
            assert_history(ctx);
            assert_eq!(ctx.deadline, by);
            let (c, p) = ctx.pins.clone().unwrap();
            let stamp =
                writer::snapshot(ctx.scratch, StoreKind::Main, |tx| c.turn_stamp(tx)).unwrap();
            let guard = ctx.main_guard()?;
            let writing = ctx.book.writing(&p, None, true, by).unwrap();
            assert_eq!(ctx.recheck(), Err(Refusal::Busy));
            writing.finish(false).unwrap();
            ctx.recheck()?;
            let next = ctx
                .book
                .immediate(
                    &p,
                    &c,
                    settlement::Action::ResetPrompt,
                    ctx.deadline,
                    move |tx| guard.revalidate(tx),
                )
                .unwrap();
            assert_eq!(ctx.recheck(), Err(Refusal::Conflict));
            ctx.advance(next.clone())?;
            Ok((c, next, stamp, ctx.env.temp().to_owned()))
        })
        .unwrap();
    assert!(!temp.exists());
    assert!(private.book().quiescent(&p).is_ok());
    private.close().unwrap();
    assert!(!scratch.socket().unwrap().exists());
    assert!(!writer::snapshot(&scratch, StoreKind::Main, |tx| stamp.current(tx)).unwrap());
    let mut next = Private::<Continuation>::open(&scratch, &settings.root, end()).unwrap();
    assert_eq!(
        next.with_call(&settings, &hook, Some(&stamp), |_| Ok(())),
        Err(Refusal::Conflict)
    );
    assert!(writer::snapshot(&scratch, StoreKind::Main, |tx| c.current(tx)).unwrap());
    next.close().unwrap();
}

#[test]
fn private_missing_child_binds_only_its_open_and_drains_before_waiter_cleanup() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    use crate::{
        hook_registration::{self, Inputs},
        lifecycle::Open,
        waiter_lock,
    };
    let (_tmp, scratch, settings, _) = offline();
    let mut private = Private::<Continuation>::open(&scratch, &settings.root, end()).unwrap();
    let hook = prepare("child", None);
    private
        .with_call(&settings, &hook, None, |ctx| {
            assert!(ctx.pins.is_none());
            let open = Hook {
                session: hook.session.clone(),
                agent: hook.agent.clone(),
                harness: hook.harness,
                action: Lifecycle::Open {
                    process: None,
                    origin: Origin::InTurn { primed: false },
                },
            };
            let inputs = Inputs {
                scratch: ctx.scratch,
                env: ctx.env,
                presence: ctx.presence()?,
            };
            let opened = hook_registration::open(
                ctx.owner,
                &mut ctx.fence,
                Open::Request(&open),
                hook.harness,
                None,
                hooks::now()?,
                inputs,
                ctx.deadline,
            )?
            .unwrap();
            assert!(!opened.kept);
            ctx.adopt(opened.consumer)?;
            let (c, p) = ctx.pins.clone().unwrap();
            let guard = ctx.main_guard()?;
            let next = ctx
                .book
                .immediate(
                    &p,
                    &c,
                    settlement::Action::Prompt,
                    ctx.deadline,
                    move |tx| guard.revalidate(tx),
                )
                .unwrap();
            ctx.advance(next.clone())?;
            drop(
                waiter_lock::acquire(ctx.scratch, &ctx.key)
                    .unwrap()
                    .unwrap(),
            );
            assert_eq!(
                waiter_lock::state(ctx.scratch, &ctx.key).unwrap(),
                waiter_lock::State::Free
            );
            let lease = ctx.book.reserve(&next, ctx.deadline).unwrap();
            let mut side = ctx
                .book
                .submit(&lease, StoreKind::Lint, |tx| {
                    tx.execute("INSERT INTO meta VALUES('pending','1')", [])
                })
                .unwrap();
            ctx.end_child()?;
            assert!(ctx.pins.is_none());
            assert_eq!(ctx.book.release(lease), Err(receipts::Error::Stale));
            assert!(matches!(
                side.poll(),
                Some(writer::Completion::Committed(1))
            ));
            assert_eq!(
                waiter_lock::state(ctx.scratch, &ctx.key).unwrap(),
                waiter_lock::State::Absent
            );
            assert!(!writer::snapshot(&scratch, StoreKind::Main, |tx| c.current(tx)).unwrap());
            Ok(())
        })
        .unwrap();
    private.close().unwrap();
}

#[test]
fn private_refuses_wrong_root_harness_generation_controls_and_oversize() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let (_tmp, scratch, settings, g) = offline();
    let hook = prepare("main", Some(g));
    let denied = |s: &Settings, h: &Hook| {
        let mut private = Private::<Continuation>::open(&scratch, &settings.root, end()).unwrap();
        let result = private.with_call(s, h, None, |_| -> Result<(), Refusal> {
            panic!("invalid admission")
        });
        private.close().unwrap();
        result
    };
    let mut changed = settings.clone();
    changed.root.push(".");
    assert_eq!(denied(&changed, &hook), Err(Refusal::Conflict));
    changed = settings.clone();
    changed
        .env
        .insert("X".into(), "x".repeat(256 * 1024).into());
    assert_eq!(denied(&changed, &hook), Err(Refusal::TooLarge));
    let mut wrong = hook.clone();
    wrong.harness = Harness::Pi;
    assert_eq!(denied(&settings, &wrong), Err(Refusal::Invalid));
    wrong.harness = Harness::Codex;
    assert_eq!(denied(&settings, &wrong), Err(Refusal::Conflict));
    wrong = prepare("main", Some(Generation(format!("g{:032x}", 0))));
    assert_eq!(denied(&settings, &wrong), Err(Refusal::Conflict));
    wrong.action = Action::Poll(squeal_hooks::WaitId(format!("w{:032x}", 0)));
    wrong.encode().unwrap();
    assert_eq!(denied(&settings, &wrong), Err(Refusal::Invalid));
}

#[test]
fn same_private_pin_and_report_survive_suspension_for_a_vote() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let (_tmp, scratch, settings, g) = offline();
    let mut private = Private::<Continuation>::open(&scratch, &settings.root, end()).unwrap();
    let hook = prepare("main", Some(g));
    let (pin, id) = private
        .with_call(&settings, &hook, None, |ctx| {
            let (c, p) = ctx.pins.as_ref().unwrap();
            let lease = ctx.book.reserve(p, ctx.deadline).unwrap();
            Ok((
                p.clone(),
                ctx.book.offer(lease, settlement::Bundle::new(c)).unwrap(),
            ))
        })
        .unwrap();
    let suspended = private.suspend(pin, id.clone()).unwrap();
    let settled = suspended
        .verdict(
            &id,
            true,
            hooks::now().unwrap(),
            end(),
            |_, _, _, _| panic!(),
        )
        .unwrap();
    assert!(settled.is_some());
}
