//! The first requester has lifecycle exclusion but has not opened its SQL read.
//! Release only after the competitor reaches the wait.
use super::*;
use crate::{
    lifecycle::{PIN_ENTER, PIN_WAIT},
    socket::native::{Operation, Prior, Reply as Native, Route, Stamp},
};

fn entry(event: Event) -> Hook {
    let mut hook = prepare("main", None);
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.started_ms = hooks::now().unwrap();
    p.event = event;
    hook
}

fn fast_hook() -> Hook {
    entry(Event::Stop {
        active: false,
        guarded: false,
    })
}

fn fast(case: &Case) -> Result<Stamp> {
    let hook = fast_hook();
    let op = Operation::EnginePreflight(case.id.clone());
    let answer = case.f.service.native(&case.f.settings, &op, &hook, end())?;
    let Native::Prelude {
        eligible: false,
        stamp: Some(stamp),
    } = Native::decode(&op, &hook, &answer)?
    else {
        panic!("expected a current consumer")
    };
    Ok(stamp)
}

fn poll(case: &Case, first: WaitId) -> Result<WaitId> {
    let reply = case.step(Action::Poll(first.clone()), |ctx, step| {
        step.defer(ctx, 250)
    })?;
    let next = pending(Ok(reply));
    assert!(next != first);
    Ok(next)
}

fn overlap<A: Send, B: Send>(
    a: impl FnOnce() -> A + Send,
    b: impl FnOnce() -> B + Send,
    while_waiting: impl FnOnce(),
) -> (A, B) {
    let (release, paused) = mpsc::channel();
    let (entered, ready) = mpsc::channel();
    let (waiting, notice) = mpsc::channel();
    thread::scope(|scope| {
        let first = scope.spawn(move || {
            PIN_ENTER.set(Some(Box::new(move || {
                entered.send(()).unwrap();
                paused.recv_timeout(Duration::from_secs(5)).unwrap();
            })));
            a()
        });
        ready.recv_timeout(Duration::from_secs(3)).unwrap();
        let second = scope.spawn(move || {
            PIN_WAIT.set(Some(waiting));
            b()
        });
        notice.recv_timeout(Duration::from_secs(3)).unwrap();
        while_waiting();
        release.send(()).unwrap();
        (first.join().unwrap(), second.join().unwrap())
    })
}

#[test]
fn preflight_and_first_slow_poll_take_turns() {
    for fast_first in [true, false] {
        let case = slow();
        let first = issue(&case);
        let preflight = || fast(&case);
        let checkout = || poll(&case, first.clone());
        let (fast_result, next) = if fast_first {
            overlap(preflight, checkout, || {})
        } else {
            let (next, fast_result) = overlap(checkout, preflight, || {});
            (fast_result, next)
        };
        fast_result.unwrap();
        let next = next.unwrap();
        assert!(matches!(
            case.call(Action::Poll(first), end()),
            Err(Refusal::Conflict)
        ));
        case.call(Action::Cancel(next), end()).unwrap();
    }
}

#[test]
fn cancel_behind_preflight_can_still_beat_a_checked_out_poll() {
    let case = slow();
    let token = issue(&case);
    let result = case.step(Action::Poll(token.clone()), |ctx, step| {
        let action = Action::Cancel(token.clone());
        let (preflight, cancel) =
            overlap(|| fast(&case), || case.call(action.clone(), end()), || {});
        preflight?;
        assert!(cancel?.matches_control(&action));
        step.defer(ctx, 250)
    });
    assert!(matches!(result, Err(Refusal::Conflict)));
    assert!(matches!(
        case.call(Action::Poll(token), end()),
        Err(Refusal::Conflict)
    ));
}

#[test]
fn original_deadline_expires_before_checkout() {
    let case = slow();
    let token = issue(&case);
    let (timed_out, notice) = mpsc::channel();
    let (preflight, ()) = overlap(
        || fast(&case),
        || {
            PIN_ENTER.set(Some(Box::new(|| panic!("expired read admitted"))));
            let by = Instant::now() + Duration::from_millis(100);
            let reply = case.call(Action::Poll(token.clone()), by);
            assert!(matches!(reply, Err(Refusal::Unavailable)));
            assert!(Instant::now() >= by);
            timed_out.send(()).unwrap();
        },
        || notice.recv_timeout(Duration::from_secs(3)).unwrap(),
    );
    preflight.unwrap();
    // The failed caller cannot retry. Its wait was never checked out.
    case.call(Action::Cancel(token), end()).unwrap();
}

#[test]
fn replacement_during_entry_does_not_redirect_either_requester() {
    let case = slow();
    let first = issue(&case);
    let f = &case.f;
    let (preflight, checkout) = overlap(
        || fast(&case),
        || poll(&case, first),
        || {
            f.service
                .unregister(&f.settings.root, &case.id, end())
                .unwrap();
            assert_ne!(case.id, f.register());
        },
    );
    assert!(matches!(preflight, Err(Refusal::Conflict)));
    assert!(matches!(checkout, Err(Refusal::Conflict)));
}

/// 032-593: a session starts while a tool hook of an older one arrives.
#[test]
fn a_hook_waits_for_a_running_registration_and_reads_only_after_it() {
    let f = Fixture::new();
    let s = &f.service;
    let g = open(s, &f.settings);
    let id = f.register();
    let hook = prepare("main", Some(g));
    let call = |by| {
        let reply = s.event(&f.settings.root, &id, &hook, by, |_, _| Ok(Miss));
        PIN_ENTER.take();
        reply
    };
    let (began, running) = mpsc::channel();
    let (finish, finished) = mpsc::channel::<()>();
    thread::scope(|scope| {
        scope.spawn(move || {
            let hold = || {
                began.send(()).unwrap();
                finished.recv().unwrap();
                Ok(())
            };
            s.lifecycle.exclusive(end(), hold).unwrap();
        });
        running.recv().unwrap();
        // It hangs: the hook answers at its own deadline and has read nothing.
        PIN_ENTER.set(Some(Box::new(|| panic!("read beside a registration"))));
        let by = Instant::now() + Duration::from_millis(100);
        assert!(call(by).is_err());
        assert!((by..by + Duration::from_millis(500)).contains(&Instant::now()));
        // It ends while the hook waits.
        let (entered, read) = mpsc::channel();
        let waiting = scope.spawn(move || {
            PIN_ENTER.set(Some(Box::new(move || entered.send(()).unwrap())));
            call(end())
        });
        let early = read.recv_timeout(Duration::from_millis(100));
        assert_eq!(early, Err(mpsc::RecvTimeoutError::Timeout));
        finish.send(()).unwrap();
        read.recv_timeout(Duration::from_secs(3)).unwrap();
        waiting.join().unwrap().unwrap();
    });
}

#[test]
fn a_real_bind_conflict_is_not_waitable() {
    let f = Fixture::new();
    let s = &f.service;
    let g = open(s, &f.settings);
    let id = f.register();
    let root = &f.settings.root;
    let hook = prepare("main", Some(g.clone()));
    let denied = || s.event(root, &id, &hook, end(), |_, _| panic!("not bound"));
    // Another harness occupying this identity prevents enrollment. The
    // durable consumer is still Claude, so this is Busy inside the bind.
    let engine = s.registry.lock().unwrap().active(root, &id, end()).unwrap();
    let other = engine
        .book
        .enroll(Hook {
            harness: Harness::Codex,
            session: hook.session.clone(),
            agent: hook.agent.clone(),
            action: g,
        })
        .unwrap();
    assert_eq!(denied(), Err(Refusal::Busy));
    engine.book.current(&other).unwrap();
    engine.book.revoke(&other).unwrap();
    s.event(root, &id, &hook, end(), |_, _| Ok(Miss)).unwrap();
}

fn parked() -> (Case, WaitId, Stamp) {
    let f = Fixture::new();
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"stop":{"requireSlowSuite":true}}"#,
    )
    .unwrap();
    open(&f.service, &f.settings);
    let id = f.register();
    let hook = entry(Event::StopSlow { guarded: false });
    let case = Case { f, id, hook };
    let stamp = fast(&case).unwrap();
    let op = Operation::Admit {
        engine: Some(case.id.clone()),
        prior: Prior::Expected(stamp.clone()),
    };
    let value = case
        .f
        .service
        .native(&case.f.settings, &op, &case.hook, end())
        .unwrap();
    let Native::Hook {
        route: Route::Engine(id),
        reply,
    } = Native::decode(&op, &case.hook, &value).unwrap()
    else {
        panic!("expected engine reply")
    };
    assert_eq!(id, case.id);
    let first = pending(Ok(reply));
    let prior = fast(&case).unwrap();
    assert!(stamp == prior);
    (case, first, prior)
}

type Gate = Box<dyn FnOnce() + Send>;

fn gates(prior_first: bool) -> (Gate, Gate) {
    let (entered, ready) = mpsc::channel();
    let (waiting, notice) = mpsc::channel();
    let lead: Gate = Box::new(move || {
        PIN_ENTER.set(Some(Box::new(move || {
            entered.send(()).unwrap();
            notice
                .recv_timeout(Duration::from_secs(3))
                .expect("second requester did not wait");
        })));
    });
    let follow: Gate = Box::new(move || {
        ready.recv_timeout(Duration::from_secs(3)).unwrap();
        PIN_WAIT.set(Some(waiting));
    });
    if prior_first {
        (lead, follow)
    } else {
        (follow, lead)
    }
}

fn prior_and_poll(prior_first: bool, hook: Hook) {
    let (case, first, stamp) = parked();
    let (prior_gate, poll_gate) = gates(prior_first);
    // Install the probes only in the driver, after bind. Stop at Admit's
    // comparison: no Fast End or Prompt mutation can change the poll's pin.
    let compare = |ctx: &mut Live<'_>, hook: &Hook| {
        thread::scope(|scope| {
            let token = first.clone();
            let poll = scope.spawn(|| {
                poll_gate();
                let reply = case
                    .call(Action::Poll(token), end())
                    .expect("first poll refused");
                // Counters are thread-local. No handoff yet, so no Groups.
                assert_eq!(Step::slow_calls(), (0, 0));
                reply
            });
            prior_gate();
            let prior = Prior::Expected(stamp.clone());
            assert!(
                ctx.compare_native_prior(hook, &prior)
                    .expect("prior refused")
                    .is_none()
            );
            let next = pending(Ok(poll.join().unwrap()));
            assert!(next != first);
            assert!(matches!(
                case.call(Action::Poll(first), end()),
                Err(Refusal::Conflict)
            ));
            case.call(Action::Cancel(next), end()).unwrap();
            Ok(Miss)
        })
    };
    case.f
        .service
        .event(&case.f.settings.root, &case.id, &hook, end(), compare)
        .unwrap();
    assert!(fast(&case).unwrap() == stamp);
    assert_eq!(Step::slow_calls(), (1, 0));
}

#[test]
fn fast_prior_before_first_slow_poll() {
    prior_and_poll(true, fast_hook());
}

#[test]
fn first_slow_poll_before_fast_prior() {
    prior_and_poll(false, fast_hook());
}

#[test]
fn first_slow_poll_before_prompt_prior() {
    prior_and_poll(false, entry(Event::Prompt { interactive: true }));
}

#[path = "pin_entry/admission.rs"]
mod admission;
