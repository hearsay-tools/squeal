use super::*;
use squeal_daemon::invocation::native::{Error, Exchange};

fn engine() -> Route {
    Route::Engine(live::id())
}
fn peer() -> Route {
    Route::History(epoch())
}
fn slow() -> Hook {
    prepare(Event::StopSlow { guarded: false })
}
fn fast() -> Hook {
    prepare(Event::Stop {
        active: false,
        guarded: false,
    })
}

type Step = (Request, Route, H);

impl Fixture {
    fn observe(&self, action: Action) -> Request {
        self.native(Operation::Observe, Hook { action, ..wait() })
    }

    fn observing(&self, hook: Hook, steps: Vec<Step>, run: impl FnOnce(Exchange)) {
        let op = Operation::Admit {
            engine: None,
            prior: expected(),
        };
        let mut script = vec![(self.native(op, hook.clone()), Route::Unbound, pending(1))];
        script.extend(steps);
        self.serve_routes(script, |owner| {
            let first = self
                .client(Target::Ready(owner))
                .admit(None, expected(), hook, &self.cancelled)
                .unwrap();
            assert!(first.route() == &Route::Unbound);
            run(first);
        });
    }
}

#[test]
fn first_engine_pending_moves_cancellation_to_tag_nine() {
    let f = Fixture::new();
    let steps = vec![
        (
            f.observe(Action::Poll(token(1))),
            Route::Unbound,
            pending(2),
        ),
        (f.observe(Action::Poll(token(2))), engine(), pending(3)),
        (
            f.engine(Action::Cancel(token(3))),
            engine(),
            H::Cancelled(token(3)),
        ),
    ];
    f.observing(slow(), steps, |first| {
        let next = first.poll(&f.cancelled).unwrap();
        assert!(next.route() == &Route::Unbound && next.reply() == &pending(2));
        let bound = next.poll(&f.cancelled).unwrap();
        assert!(bound.route() == &engine() && bound.reply() == &pending(3));
        bound.cancel().unwrap();
    });
}

#[test]
fn first_engine_owns_the_next_poll_and_vote() {
    let f = Fixture::new();
    let (action, ack) = vote(true);
    let wake = held(1, Answer::Wake("awake".into()));
    let steps = vec![
        (f.observe(Action::Poll(token(1))), engine(), pending(2)),
        (f.engine(Action::Poll(token(2))), engine(), wake.clone()),
        (f.engine(action), engine(), ack),
    ];
    f.observing(wait(), steps, |first| {
        let bound = first.poll(&f.cancelled).unwrap();
        let terminal = bound.poll(&f.cancelled).unwrap();
        assert!(terminal.reply() == &wake && terminal.route() == &engine());
        assert!(terminal.verdict(true, &f.cancelled).unwrap());
    });
}

#[test]
fn terminal_peer_votes_only_on_the_issuing_epoch() {
    let f = Fixture::new();
    let (action, ack) = vote(false);
    let steps = vec![
        (
            f.observe(Action::Poll(token(1))),
            peer(),
            held(1, Answer::Context("news".into())),
        ),
        (f.history(action), peer(), ack),
    ];
    f.observing(fast(), steps, |first| {
        let terminal = first.poll(&f.cancelled).unwrap();
        assert!(terminal.route() == &peer());
        assert!(!terminal.verdict(false, &f.cancelled).unwrap());
    });
}

#[test]
fn an_observation_echoes_only_the_latest_cancel_and_cannot_vote_while_pending() {
    let f = Fixture::new();
    for id in [1, 2] {
        let steps = vec![
            (
                f.observe(Action::Poll(token(1))),
                Route::Unbound,
                pending(2),
            ),
            (
                f.observe(Action::Cancel(token(2))),
                Route::Unbound,
                H::Cancelled(token(id)),
            ),
        ];
        f.observing(wait(), steps, |first| {
            let next = first.poll(&f.cancelled).unwrap();
            assert_eq!(next.cancel().is_ok(), id == 2);
        });
    }
    f.observing(wait(), vec![], |first| {
        assert_eq!(first.verdict(true, &f.cancelled), Err(Error::Invalid));
    });
}

#[test]
fn no_fast_engine_switch_or_changed_family_or_generation_during_or_after_binding() {
    let f = Fixture::new();
    let block = || held(1, Answer::Block("hold".into()));
    let wrong = || held(2, Answer::Wake("foreign".into()));
    for (hook, route, reply) in [
        (fast(), engine(), pending(2)),
        (fast(), engine(), block()),
        (wait(), peer(), block()),
        (wait(), peer(), wrong()),
        (wait(), engine(), block()),
        (wait(), engine(), wrong()),
    ] {
        f.observing(
            hook,
            vec![(f.observe(Action::Poll(token(1))), route, reply)],
            |first| {
                assert!(matches!(first.poll(&f.cancelled), Err(Error::Invalid)));
            },
        );
    }
    for reply in [block(), wrong()] {
        let steps = vec![
            (f.observe(Action::Poll(token(1))), engine(), pending(2)),
            (f.engine(Action::Poll(token(2))), engine(), reply),
        ];
        f.observing(wait(), steps, |first| {
            let bound = first.poll(&f.cancelled).unwrap();
            assert!(matches!(bound.poll(&f.cancelled), Err(Error::Invalid)));
        });
    }
}

#[test]
fn a_replayed_wait_cancels_only_the_outstanding_observation() {
    let f = Fixture::new();
    for route in [Route::Unbound, engine()] {
        let steps = vec![
            (f.observe(Action::Poll(token(1))), route, pending(1)),
            (
                f.observe(Action::Cancel(token(1))),
                Route::Unbound,
                H::Cancelled(token(1)),
            ),
        ];
        f.observing(slow(), steps, |first| {
            assert!(first.poll(&f.cancelled).is_err());
        });
    }
}

#[test]
fn a_replacement_desk_cannot_take_an_observation_or_its_cancel() {
    let f = Fixture::new();
    let first = f.serve_routes(vec![(f.admit(None), Route::Unbound, pending(1))], |owner| {
        f.client(Target::Ready(owner))
            .admit(None, expected(), wait(), &f.cancelled)
            .unwrap()
    });
    f.serve(vec![], |_| {
        assert!(matches!(first.poll(&f.cancelled), Err(Error::Transport(_))));
    });
}

#[test]
fn a_pinned_wait_can_bind_directly_to_an_engine_offer() {
    let f = Fixture::new();
    let mut hook = wait();
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.generation = Some(generation(1));
    let (action, ack) = vote(true);
    let steps = vec![
        (
            f.observe(Action::Poll(token(1))),
            engine(),
            held(1, Answer::Wake("awake".into())),
        ),
        (f.engine(action), engine(), ack),
    ];
    f.observing(hook, steps, |first| {
        let terminal = first.poll(&f.cancelled).unwrap();
        assert!(terminal.route() == &engine());
        assert!(terminal.verdict(true, &f.cancelled).unwrap());
    });
}

#[path = "observe/first.rs"]
mod first;
