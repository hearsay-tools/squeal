use super::*;
use crate::service::hooks::peer_fast::{Input, Resume};

impl crate::service::unbound::Progress for Resume {
    fn retained(&self) -> Result<crate::service::unbound::Retained<'_>, Refusal> {
        Ok(crate::service::unbound::Retained {
            slow: None,
            other_bytes: self.retained_bytes()?,
        })
    }
}

fn start(f: &Fixture, h: &Hook) -> Input {
    let prior = prior(f, h);
    Input::expected(&prior).unwrap()
}

fn delayed(f: &Fixture, h: &mut Hook) -> Resume {
    // Setup (including repository creation) is not part of this event.
    let Action::Prepare(p) = &mut h.action else {
        unreachable!()
    };
    p.started_ms = hooks::now().unwrap();
    let before = f.service.writers[0].stats().submitted;
    let result = f
        .service
        .peer_fast(
            &f.settings,
            h,
            start(f, h),
            hooks::peer_fast::expiry(h, end()).unwrap(),
            || panic!("early win"),
            |_, _| unreachable!(),
        )
        .unwrap();
    let Continue((state, ms)) = result else {
        panic!("expected delay")
    };
    assert!((1..=100).contains(&ms));
    assert!(state.retained_bytes().unwrap() < 1024);
    assert_eq!(before, f.service.writers[0].stats().submitted);
    state
}

#[test]
fn cancelled_after_delay_never_reserves_or_ends() {
    let mut h = main(false);
    let f = registered(&h);
    stopped(&f);
    write(&f, PENDING);
    let state = delayed(&f, &mut h);
    let table = crate::service::unbound::Table::default();
    let slot = table
        .reserve(
            &f.settings,
            &h,
            hooks::peer_fast::expiry(&h, end()).unwrap(),
        )
        .unwrap();
    let id = slot.park(state).unwrap();
    let poll = Hook {
        action: Action::Poll(id.clone()),
        ..h.clone()
    };
    let (mut slot, state) = table.poll(&f.settings, &poll).unwrap();
    let original = slot.original().clone();
    let cancel = Hook {
        action: Action::Cancel(id),
        ..h.clone()
    };
    write(&f, "DELETE FROM test_file_keys");
    let before = f.service.writers[0].stats().submitted;
    let result = f.service.peer_fast(
        &f.settings,
        &original,
        Input::Resume(state),
        slot.expiry(),
        || {
            table.cancel(&f.settings, &cancel).unwrap();
            slot.win().is_ok()
        },
        |_, _| unreachable!(),
    );
    assert!(matches!(result, Err(Refusal::Conflict)));
    assert_eq!(before, f.service.writers[0].stats().submitted);
    assert!(turn(&f, &h).unwrap().idle.is_none());
}

#[test]
fn matching_resume_offers_stopped_news_on_the_peer_book() {
    let mut h = main(false);
    let f = registered(&h);
    stopped(&f);
    write(&f, PENDING);
    let state = delayed(&f, &mut h);
    write(&f, "DELETE FROM test_file_keys");
    let mut won = false;
    let mut epoch = None;
    let result = f
        .service
        .peer_fast(
            &f.settings,
            &h,
            Input::Resume(state),
            end(),
            || {
                won = true;
                true
            },
            |route, reply| {
                epoch = route;
                Ok(reply.encode()?)
            },
        )
        .unwrap();
    assert!(won && turn(&f, &h).unwrap().idle.is_none());
    let Some(crate::socket::native::Route::History(id)) = epoch else {
        panic!()
    };
    let Reply::Answer {
        report: Some(report),
        answer: Answer::Block(text),
        ..
    } = Reply::decode(&result.break_value().unwrap()).unwrap()
    else {
        panic!()
    };
    assert!(text.as_str().unwrap().contains("daemon is stopped"));
    h.action = Action::Verdict {
        report,
        accepted: true,
    };
    let value = HistoryAccess(&f.service)
        .admit(
            &f.settings,
            &h,
            HistoryRequest::Bound(&id),
            end(),
            |access| Ok(hooks::drive(access.call()?, &h)?.encode()?),
        )
        .unwrap();
    assert!(Reply::decode(&value).unwrap().matches_control(&h.action));
}

fn reject(f: &Fixture, h: &Hook, input: Input, why: Refusal) {
    let before = f.service.writers[0].stats().submitted;
    let result = f.service.peer_fast(
        &f.settings,
        h,
        input,
        end(),
        || panic!("early win"),
        |_, _| unreachable!(),
    );
    assert_eq!(result.err(), Some(why));
    assert_eq!(before, f.service.writers[0].stats().submitted);
}

#[test]
fn no_launch_or_stale_preparation_after_a_delay() {
    let mut h = main(false);
    let f = registered(&h);
    reject(&f, &h, start(&f, &h), Refusal::Unavailable);
    assert!(turn(&f, &h).unwrap().idle.is_none());
    stopped(&f);
    write(&f, PENDING);
    let state = delayed(&f, &mut h);
    let Action::Prepare(p) = &mut h.action else {
        unreachable!()
    };
    p.command = "different".into();
    reject(&f, &h, Input::Resume(state), Refusal::Conflict);
    let state = delayed(&f, &mut h);
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"stop":{"waitMs":1499}}"#,
    )
    .unwrap();
    reject(&f, &h, Input::Resume(state), Refusal::Conflict);
    assert!(turn(&f, &h).unwrap().idle.is_none());
}

#[test]
fn retired_epoch_and_arriving_engine_cannot_resume_fast() {
    let mut h = main(false);
    let f = registered(&h);
    stopped(&f);
    write(&f, PENDING);
    let state = delayed(&f, &mut h);
    let before = prior(&f, &h);
    let mut stale = h.clone();
    let other = delayed(&f, &mut stale);
    f.service.tick(Instant::now() + Duration::from_secs(120));
    reject(&f, &stale, Input::Resume(other), Refusal::Conflict);
    assert!(f.service.registry.lock().unwrap().bindings().is_empty());
    let mut next = h.clone();
    let fresh = delayed(&f, &mut next);
    reject(&f, &h, Input::Resume(state), Refusal::Conflict);
    let _engine = f.register();
    reject(&f, &next, Input::Resume(fresh), Refusal::Conflict);
    assert!(before == prior(&f, &h));
}

fn prompt(f: &Fixture, h: &Hook) {
    peer(f, h, |ctx| {
        let (c, p) = ctx.pins.as_ref().unwrap();
        let next = ctx
            .book
            .immediate(p, c, settlement::Action::Prompt, end(), |_| Ok(true))
            .unwrap();
        ctx.advance(next)
    })
    .unwrap();
}

#[test]
fn new_turn_and_new_generation_each_invalidate_a_resume() {
    let mut h = main(false);
    h.harness = Harness::ClaudeCode;
    let f = registered(&h);
    stopped(&f);
    write(&f, PENDING);
    let state = delayed(&f, &mut h);
    prompt(&f, &h);
    reject(&f, &h, Input::Resume(state), Refusal::Conflict);
    let state = delayed(&f, &mut h);
    let next = open(&f.service, &f.settings);
    reject(&f, &h, Input::Resume(state), Refusal::Conflict);
    assert!(matches!(prior(&f,&h), Prior::Expected(s) if s.generation == next));
}

#[test]
fn marked_child_checks_the_exact_nonce_and_fork_must_win_before_cleanup() {
    let mut h = stop(
        "child",
        Event::SubagentStop {
            fork: false,
            active: true,
        },
    );
    let f = registered(&h);
    stopped(&f);
    write(&f, PENDING);
    let Native::Prelude {
        stamp: Some(left), ..
    } = peer(&f, &h, |ctx| leave(ctx, &h)).unwrap()
    else {
        panic!()
    };
    let state = delayed(&f, &mut h);
    peer(&f, &h, |ctx| {
        let (c, p) = ctx.pins.as_ref().unwrap();
        let (next, _) = ctx
            .book
            .mark_leaving(p, c, left.leave.as_ref().unwrap().at, end(), |_| Ok(true))
            .unwrap();
        ctx.advance(next)
    })
    .unwrap();
    reject(&f, &h, Input::Resume(state), Refusal::Conflict);
    assert!(prior(&f, &h) != Prior::Expected(left.clone()));
    let h = stop(
        "child",
        Event::SubagentStop {
            fork: true,
            active: false,
        },
    );
    for win in [false, true] {
        let mut stamp = left.clone();
        stamp.leave = None;
        let result = f.service.peer_fast(
            &f.settings,
            &h,
            Input::Start(stamp),
            end(),
            || win,
            |route, reply| {
                assert!(matches!(
                    route,
                    Some(crate::socket::native::Route::History(_))
                ));
                silent(reply);
                Ok(object! {})
            },
        );
        if win {
            assert!(matches!(result, Ok(Break(_))));
        } else {
            assert_eq!(result.err(), Some(Refusal::Conflict));
        }
        assert_eq!(turn(&f, &h).is_none(), win);
    }
}

#[path = "peer_git.rs"]
mod git;

#[path = "dispatch.rs"]
mod dispatch;
