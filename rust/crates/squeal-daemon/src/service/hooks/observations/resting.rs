//! 032-942: the two halves of a Stop on a root whose engine rests. One
//! consumer has one turn there too, for its votes as for its steps.
use super::*;
use crate::lifecycle::{PIN_ENTER, PIN_WAIT};
use crate::service::hooks::peer_fast;
use std::sync::mpsc::channel;

#[path = "resting/others.rs"]
mod others;

const BOTH: [Harness; 2] = [Harness::ClaudeCode, Harness::Codex];

fn owed(harness: Harness) -> (Case, Hook, Stamp) {
    rested(live(harness, 10000, RED))
}

/// A failure is recorded and owed, then the root loses its engine.
fn rested(c: Case) -> (Case, Hook, Stamp) {
    c.write(Write::Prompt);
    c.event(|ctx| {
        let h = ctx.engine().unwrap();
        h.request_groups(&["suite"], end()).unwrap();
        wait(|| h.last().is_ok_and(|o| o.notifications > 0 && !o.running));
    });
    let (slow, stamp) = peer(&c);
    mark_stopped(&c);
    (c, slow, stamp)
}

fn fast(slow: &Hook) -> Hook {
    let mut hook = slow.clone();
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.started_ms = hooks::now().unwrap();
    p.event = Event::Stop {
        guarded: false,
        active: false,
    };
    hook
}

fn stop(c: &Case, slow: &Hook, stamp: Stamp) -> Result<(Route, Reply), Refusal> {
    let prior = Prior::Expected(stamp);
    let op = Operation::Admit {
        engine: None,
        prior,
    };
    dispatch(c, &fast(slow), op)
}

#[track_caller]
fn failure(answer: Result<(Route, Reply), Refusal>) -> (String, ReportId) {
    let (Route::History(epoch), reply) = answer.expect("Fast lost to the other half") else {
        panic!("expected the peer epoch")
    };
    let Reply::Answer {
        answer: Answer::Block(text) | Answer::Context(text),
        report: Some(report),
        ..
    } = reply
    else {
        panic!("expected a failure report")
    };
    assert!(text.as_str().unwrap().contains("owed"));
    (epoch, report)
}

fn vote(
    c: &Case,
    hook: &Hook,
    (epoch, report): (String, ReportId),
    accepted: bool,
) -> Result<Reply, Refusal> {
    let vote = control(hook, Action::Verdict { report, accepted });
    dispatch(c, &vote, Operation::Control { epoch }).map(|(_, reply)| reply)
}

/// The Stop of the next turn tells the failure exactly when it is still owed.
fn next_turn(c: &Case, slow: &Hook, owed: bool) {
    let stamp = history(c, slow, |ctx| {
        assert_eq!(immediate(ctx, Write::Prompt, |_| Ok(true))?, Applied::Done);
        let consumer = &ctx.pins.as_ref().unwrap().0;
        let turn = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| consumer.turn_stamp(tx));
        Ok(turn.unwrap().stamp(None))
    })
    .unwrap();
    let again = stop(c, slow, stamp);
    if owed {
        vote(c, slow, failure(again), true).unwrap();
    } else {
        silent(again.unwrap().1);
    }
}

/// Lets the threads that hold the state go, also when a call panics. Else a
/// failed test would hang.
struct Release;

impl Drop for Release {
    fn drop(&mut self) {
        drop((PIN_ENTER.take(), PIN_WAIT.take()));
    }
}

/// Runs `call` while the write of `first` lies in the queue of a store that
/// does not write. The store goes on when `call` waits for its turn or gave up.
fn during_write<F: Send, T>(
    c: &Case,
    first: impl FnOnce() -> F + Send,
    call: impl FnOnce() -> T,
) -> (F, T) {
    let (waiting, notice) = channel();
    std::thread::scope(|scope| {
        let release = scope.spawn(|| c.f.stall()).join().unwrap();
        let first = scope.spawn(first);
        wait(|| c.f.service.writers[0].stats().depth > 0);
        scope.spawn(move || {
            let _: std::result::Result<(), _> = notice.recv();
            release.send(()).unwrap();
        });
        PIN_WAIT.set(Some(waiting));
        let free = Release;
        let result = call();
        drop(free);
        (first.join().unwrap(), result)
    })
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_vote_during_record_wait_pays_only_delivered_news() {
    for harness in BOTH {
        for accepted in [true, false] {
            let (c, slow, stamp) = owed(harness);
            let report = failure(stop(&c, &slow, stamp.clone()));
            let (waits, voted) = during_write(
                &c,
                || start_slow(&c, &slow, stamp),
                || vote(&c, &slow, report, accepted),
            );
            pending_slow(waits);
            assert!(
                matches!(voted.expect("vote lost to RecordWait"), Reply::Verdict { accepted: a, .. } if a == accepted)
            );
            next_turn(&c, &slow, !accepted);
        }
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn slow_during_the_write_of_a_vote_keeps_its_wait() {
    for harness in BOTH {
        let (c, slow, stamp) = owed(harness);
        let report = failure(stop(&c, &slow, stamp.clone()));
        let (voted, waits) = during_write(
            &c,
            || vote(&c, &slow, report, true),
            || start_slow(&c, &slow, stamp),
        );
        voted.expect("vote lost to Slow");
        pending_slow(waits);
        next_turn(&c, &slow, false);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn no_half_and_no_vote_loses_to_another_requester() {
    for harness in BOTH {
        let (c, slow, stamp) = owed(harness);
        let told = beside(&c, true, || stop(&c, &slow, stamp.clone()));
        let voted = beside(&c, false, || vote(&c, &slow, failure(told), true));
        voted.expect("vote lost to another requester");
        // Refused, Slow would end without its wait.
        pending_slow(beside(&c, true, || start_slow(&c, &slow, stamp)));
        next_turn(&c, &slow, false);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn no_half_and_no_vote_loses_to_a_session_that_changes() {
    for harness in BOTH {
        let (c, slow, stamp) = owed(harness);
        let told = during_change(&c, || stop(&c, &slow, stamp.clone()));
        let voted = during_change(&c, || vote(&c, &slow, failure(told), true));
        voted.expect("vote lost to a change");
        pending_slow(during_change(&c, || start_slow(&c, &slow, stamp)));
        next_turn(&c, &slow, false);
    }
}

fn start_slow(c: &Case, slow: &Hook, stamp: Stamp) -> Result<(Route, Reply), Refusal> {
    let prior = Prior::Expected(stamp);
    dispatch(
        c,
        slow,
        Operation::Admit {
            engine: None,
            prior,
        },
    )
}

#[track_caller]
fn pending_slow(reply: Result<(Route, Reply), Refusal>) {
    pending(reply.expect("Slow lost its wait").1);
}

/// Runs `call` while another request has the lifecycle of the clone: from the
/// start, or from after the bind (`bound`). That one leaves when `call` waits
/// for it or gave up.
fn beside<T>(c: &Case, bound: bool, call: impl FnOnce() -> T) -> T {
    let (go, going) = channel();
    let (hold, held) = channel();
    let (wait, waiting) = channel::<()>();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            going.recv().expect("the moment never came");
            let work = || {
                hold.send(()).unwrap();
                let _ = waiting.recv();
                Ok(())
            };
            c.f.service.lifecycle.live_requester(end(), work).unwrap();
        });
        let _free = Release;
        let moment = move || {
            go.send(()).unwrap();
            held.recv().unwrap();
            PIN_WAIT.set(Some(wait));
        };
        if bound {
            PIN_ENTER.set(Some(Box::new(moment)));
        } else {
            moment();
        }
        call()
    })
}

/// Runs `call` while a session elsewhere in the clone starts or ends.
fn during_change<T>(c: &Case, call: impl FnOnce() -> T) -> T {
    let (wait, waiting) = channel::<()>();
    let registry = &c.f.service.registry;
    registry.lock().unwrap().begin_change(end()).unwrap();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            let _ = waiting.recv();
            registry.lock().unwrap().release_change();
        });
        let _free = Release;
        PIN_WAIT.set(Some(wait));
        call()
    })
}

/// A step that is refused after its offer sends nothing, so no vote comes. The
/// next Stop lost to that offer until it expired (032-996).
#[test]
#[ignore = "requires paired Node executables"]
fn a_refused_stop_leaves_no_offer_behind() {
    for harness in BOTH {
        let (c, slow, stamp) = owed(harness);
        let (service, settings, hook) = (&c.f.service, &c.f.settings, fast(&slow));
        let expiry = peer_fast::expiry(&hook, end()).unwrap();
        let slot = service
            .observations
            .reserve(settings, &hook, expiry)
            .unwrap();
        let input = peer_fast::Input::expected(&Prior::Expected(stamp.clone())).unwrap();
        let refused = service.fast_observation(settings, slot, input, end(), |_, reply| {
            assert!(matches!(
                reply,
                Reply::Answer {
                    report: Some(_),
                    ..
                }
            ));
            Err(Refusal::Unavailable)
        });
        assert!(matches!(refused, Err(Refusal::Unavailable)));
        let told = failure(stop(&c, &slow, stamp));
        vote(&c, &slow, told, true).unwrap();
        next_turn(&c, &slow, false);
    }
}
