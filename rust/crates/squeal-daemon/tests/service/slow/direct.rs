use super::*;
use crate::service::hooks::drive::Step;
use crate::socket::native::{Operation, Prior, Reply as Native, Route, Stamp};

fn direct(c: &Case) -> Hook {
    let mut hook = c.hook();
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.generation = None;
    hook
}

fn expected(c: &Case) -> Stamp {
    let mut stamp = None;
    c.event(|ctx| {
        let (consumer, _) = ctx.pins.as_ref().unwrap();
        stamp = Some(
            writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                Ok(consumer.turn_stamp(tx)?.stamp(None))
            })
            .unwrap(),
        );
    });
    stamp.unwrap()
}

fn admit(c: &Case, prior: Prior, hook: Hook) -> Result<Reply, Refusal> {
    let op = Operation::Admit {
        engine: Some(c.id.clone()),
        prior,
    };
    let value = c.f.service.dispatch(
        Request::Native {
            settings: c.f.settings.clone(),
            op: op.clone(),
            hook: hook.clone(),
        },
        end(),
    )?;
    let Native::Hook {
        route: Route::Engine(id),
        reply,
    } = Native::decode(&op, &hook, &value).unwrap()
    else {
        panic!("expected engine reply")
    };
    assert_eq!(id, c.id);
    Ok(reply)
}

#[test]
fn first_native_slow_records_once_then_tag_nine_polls_and_cancels() {
    let c = required(Harness::Codex);
    assert!(!c.state().1);
    let wait = pending(start(&c));
    assert!(c.state().1);
    let next = pending(c.send(Action::Poll(wait)).unwrap());
    c.send(Action::Cancel(next.clone())).unwrap();
    assert!(matches!(c.send(Action::Poll(next)), Err(Refusal::Conflict)));
    assert_free(&c);
    assert_eq!(Step::slow_calls(), (1, 0));
}

fn assert_free(c: &Case) {
    c.event(|ctx| {
        let (_, pin) = ctx.pins.as_ref().unwrap();
        let lease = ctx.book.reserve(pin, end()).unwrap();
        ctx.book.release(lease).unwrap();
        let id = ctx
            .book
            .wait(pin, receipts::WaitKind::Slow, end(), None)
            .unwrap();
        ctx.book.cancel(pin, &id).unwrap();
    });
}

#[test]
fn guarded_stale_and_refused_calls_never_record_or_park() {
    let c = required(Harness::ClaudeCode);
    let mut stale = expected(&c);
    stale.turn += 1;
    assert_eq!(
        admit(&c, Prior::Expected(stale), direct(&c)).err(),
        Some(Refusal::Conflict)
    );
    let mut stale = expected(&c);
    stale.generation = Generation(format!("g{}", "ab".repeat(16)));
    assert_eq!(
        admit(&c, Prior::Expected(stale), direct(&c)).err(),
        Some(Refusal::Conflict)
    );
    let prior = Prior::Expected(expected(&c));
    let mut absent = direct(&c);
    absent.session = "other".into();
    assert_eq!(
        admit(&c, prior.clone(), absent).err(),
        Some(Refusal::Conflict)
    );
    assert_eq!(
        admit(&c, prior.clone(), c.hook()).err(),
        Some(Refusal::Invalid)
    );
    let mut guarded = direct(&c);
    let Action::Prepare(p) = &mut guarded.action else {
        unreachable!()
    };
    p.event = Event::StopSlow { guarded: true };
    silent(admit(&c, prior, guarded).unwrap());
    assert!(!c.state().1);
    assert_eq!(Step::slow_calls(), (0, 0));
    assert_free(&c);
}

#[test]
fn durable_turn_change_alone_between_compare_and_record_refuses_without_a_lease() {
    let c = std::rc::Rc::new(required(Harness::ClaudeCode));
    let before = expected(&c);
    let epoch = c.state().2;
    let case = c.clone();
    Step::before_slow_effect(move || {
        case.event(|ctx| {
            let consumer = ctx.pins.as_ref().unwrap().0.clone();
            // Deliberately leave the receipt pin alone: only the writer's
            // comparison with the original durable stamp can catch this.
            let mut ticket = case.f.service.writers[0]
                .submit(Job::new(
                    consumer.key().identity().worktree_id.clone(),
                    Priority::Edit,
                    move |tx| consumer.advance_turn(tx),
                ))
                .unwrap();
            wait(|| match ticket.poll() {
                None => false,
                Some(writer::Completion::Committed(())) => true,
                _ => panic!("expected a turn advance"),
            });
        });
    });
    assert_eq!(
        admit(&c, Prior::Expected(before.clone()), direct(&c)).err(),
        Some(Refusal::Conflict)
    );
    assert_eq!(expected(&c).turn, before.turn + 1);
    let (turn, recorded, local) = c.state();
    assert!(!recorded && turn.holds == 0 && local == epoch);
    assert_free(&c);
    let wait = pending(start(&c));
    c.send(Action::Cancel(wait)).unwrap();
    assert!(c.state().1);
}

#[test]
fn policy_change_does_not_reseed_a_parked_native_wait() {
    let c = required(Harness::ClaudeCode);
    let wait = pending(start(&c));
    fs::write(
        c.f.settings.root.join("squeal.config.json"),
        r#"{"stop":{"requireSlowSuite":true,"slowWaitMs":123}}"#,
    )
    .unwrap();
    assert!(c.send(Action::Poll(wait)).is_err());
    assert_eq!(Step::slow_calls(), (1, 0));
    assert_free(&c);
}

pub(super) fn start(c: &Case) -> Reply {
    admit(c, Prior::Expected(expected(c)), direct(c)).unwrap()
}

#[test]
fn native_pending_survives_fast_end_writing_during_first_park() {
    during_fast_end(required(Harness::Codex), |c| {
        admit(c, Prior::Expected(expected(c)), direct(c))
    });
    assert_eq!(Step::slow_calls(), (1, 0));
}

pub(super) fn during_fast_end(c: Case, start: impl FnOnce(&Case) -> Result<Reply, Refusal>) {
    let c = std::rc::Rc::new(c);
    let case = c.clone();
    let (send, receive) = mpsc::sync_channel(1);
    Step::before_slow_check(move |_| {
        let service = &case.f.service;
        let engine = service
            .registry
            .lock()
            .unwrap()
            .active(&case.f.settings.root, &case.id, end())
            .unwrap();
        case.event(|ctx| {
            let (consumer, pin) = ctx.pins.clone().unwrap();
            let release = case.f.stall();
            let writing = std::thread::spawn(move || {
                let action = Write::End {
                    idle: Idle {
                        handoff_ms: Some(hooks::now().unwrap() as u64),
                        ..Idle::default()
                    },
                    at_revision: None,
                };
                engine
                    .book
                    .immediate(&pin, &consumer, action, end(), |_| Ok(true))
                    .unwrap();
            });
            wait(|| {
                service.writers[0].stats().depth > 0
                    && matches!(
                        ctx.book.quiescent(&ctx.pins.as_ref().unwrap().1),
                        Err(receipts::Error::Busy)
                    )
            });
            send.send((release, writing)).unwrap();
        });
    });
    let reply = start(&c);
    let (release, writing) = receive.try_recv().unwrap();
    release.send(()).unwrap();
    writing.join().unwrap();
    let id = pending(reply.unwrap());
    c.send(Action::Cancel(id)).unwrap();
    assert_free(&c);
}

fn recorded_failure(harness: Harness) -> (Case, Prior, Hook) {
    let c = live::live(harness, 10000, live::RED);
    c.write(Write::Prompt);
    c.event(|ctx| {
        let h = ctx.engine().unwrap();
        h.request_groups(&["suite"], end()).unwrap();
        wait(|| h.last().is_ok_and(|o| o.notifications > 0 && !o.running));
    });
    let prior = Prior::Expected(expected(&c));
    let mut fast = direct(&c);
    let Action::Prepare(p) = &mut fast.action else {
        unreachable!()
    };
    p.event = Event::Stop {
        guarded: false,
        active: false,
    };
    (c, prior, fast)
}

fn during_record<T>(c: &Case, run: impl FnOnce() -> T) -> (T, WaitId) {
    use crate::lifecycle::PIN_WAIT;
    let (waiting, notice) = mpsc::channel();
    std::thread::scope(|scope| {
        let release = scope.spawn(|| c.f.stall()).join().unwrap();
        let slow = scope.spawn(|| pending(start(c)));
        c.event(|ctx| {
            let pin = &ctx.pins.as_ref().unwrap().1;
            wait(|| {
                c.f.service.writers[0].stats().depth > 0
                    && matches!(ctx.book.quiescent(pin), Err(receipts::Error::Busy))
            });
        });
        // Release RecordWait only when the caller waits or has given up.
        scope.spawn(move || {
            let _ = notice.recv_timeout(Duration::from_secs(3));
            release.send(()).unwrap();
        });
        PIN_WAIT.set(Some(waiting));
        let answer = run();
        drop(PIN_WAIT.take());
        let token = slow.join().unwrap();
        (answer, token)
    })
}

fn failure(answer: Result<Reply, Refusal>) -> ReportId {
    let Reply::Answer {
        answer: Answer::Block(text) | Answer::Context(text),
        report: Some(report),
        ..
    } = answer.expect("Fast lost to RecordWait")
    else {
        panic!("expected a failure report")
    };
    assert!(text.as_str().unwrap().contains("owed"));
    report
}

#[test]
#[ignore = "requires paired Node executables"]
fn live_fast_stop_waits_for_slow_to_finish_recording() {
    for harness in [Harness::ClaudeCode, Harness::Codex] {
        let (c, prior, fast) = recorded_failure(harness);
        let (answer, token) = during_record(&c, || admit(&c, prior, fast));
        c.vote(failure(answer), true);
        let next = pending(c.send(Action::Poll(token)).unwrap());
        c.send(Action::Cancel(next)).unwrap();
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn live_fast_vote_during_record_wait_pays_only_delivered_news() {
    for harness in [Harness::ClaudeCode, Harness::Codex] {
        for accepted in [true, false] {
            let (c, prior, fast) = recorded_failure(harness);
            let report = failure(admit(&c, prior, fast.clone()));
            let (vote, token) = during_record(&c, || c.send(Action::Verdict { report, accepted }));
            assert!(
                matches!(vote.expect("vote lost to RecordWait"), Reply::Verdict { accepted: a, .. } if a == accepted)
            );
            c.send(Action::Cancel(token)).unwrap();
            c.write(Write::Prompt);
            let again = admit(&c, Prior::Expected(expected(&c)), fast);
            if accepted {
                silent(again.unwrap());
            } else {
                c.vote(failure(again), true);
            }
        }
    }
}
