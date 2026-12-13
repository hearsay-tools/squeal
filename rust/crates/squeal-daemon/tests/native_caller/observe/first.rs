use super::*;

fn opened() -> H {
    H::Answer {
        generation: Some(generation(42)),
        report: None,
        answer: Answer::Context("registration".into()),
    }
}

impl Fixture {
    fn first_fast(&self, route: Route, reply: H) -> Step {
        let op = Operation::Admit {
            engine: None,
            prior: Prior::Missing,
        };
        (self.native(op, fast()), route, reply)
    }

    fn start_fast(&self, owner: Pong) -> Result<Exchange, Error> {
        self.client(Target::Ready(owner))
            .admit(None, Prior::Missing, fast(), &self.cancelled)
    }

    fn rotated_fast(&self) -> Vec<Step> {
        vec![
            self.first_fast(Route::Unbound, pending(1)),
            (
                self.observe(Action::Poll(token(1))),
                Route::Unbound,
                pending(2),
            ),
        ]
    }

    fn cancel_fast(&self, echo: u8) -> Step {
        (
            self.observe(Action::Cancel(token(2))),
            Route::Unbound,
            H::Cancelled(token(echo)),
        )
    }
}

#[test]
fn first_fast_returns_the_opened_generation_on_immediate_or_deferred_history() {
    let f = Fixture::new();
    let mut deferred = f.rotated_fast();
    deferred.push((f.observe(Action::Poll(token(2))), peer(), opened()));
    for steps in [vec![f.first_fast(peer(), opened())], deferred] {
        let polls = steps.len() - 1;
        f.serve_routes(steps, |owner| {
            let mut call = f.start_fast(owner).unwrap();
            for id in [1, 2].into_iter().take(polls) {
                assert!(call.route() == &Route::Unbound && call.reply() == &pending(id));
                call = call.poll(&f.cancelled).unwrap();
            }
            assert!(call.route() == &peer() && call.reply() == &opened());
            assert_eq!(call.verdict(true, &f.cancelled), Err(Error::Invalid));
        });
    }
}

#[test]
fn first_fast_rechecks_the_original_admission_after_rotation() {
    let f = Fixture::new();
    let wake = H::Answer {
        generation: Some(generation(42)),
        report: None,
        answer: Answer::Wake("wrong family".into()),
    };
    let block = H::Answer {
        generation: Some(generation(42)),
        report: None,
        answer: Answer::Block("wrong route".into()),
    };
    // All four are legal Observe replies for some *other* Prepare.
    for (route, reply) in [
        (engine(), pending(3)),
        (engine(), block),
        (peer(), wake),
        (peer(), held(42, Answer::Context("no receipt".into()))),
    ] {
        let mut steps = f.rotated_fast();
        steps.push((f.observe(Action::Poll(token(2))), route, reply));
        f.serve_routes(steps, |owner| {
            let next = f.start_fast(owner).unwrap().poll(&f.cancelled).unwrap();
            assert!(matches!(next.poll(&f.cancelled), Err(Error::Invalid)));
        });
    }
}

#[test]
fn refused_first_fast_poll_cancels_the_latest_unbound_wait() {
    use squeal_daemon::socket::Refusal;
    let f = Fixture::new();
    let no_generation = H::Answer {
        generation: None,
        report: None,
        answer: Answer::Silent,
    };
    // The desk's Observe encoder refuses these before the caller can bind.
    for (route, reply) in [
        (Route::Private, opened()),
        (Route::Unbound, pending(2)),
        (peer(), pending(3)),
        (peer(), no_generation),
    ] {
        let mut steps = f.rotated_fast();
        steps.push((f.observe(Action::Poll(token(2))), route, reply));
        steps.push(f.cancel_fast(2));
        f.serve_routes(steps, |owner| {
            let next = f.start_fast(owner).unwrap().poll(&f.cancelled).unwrap();
            assert!(matches!(
                next.poll(&f.cancelled),
                Err(Error::Refused(Refusal::Invalid))
            ));
        });
    }
}

#[test]
fn first_fast_cancel_requires_the_rotated_token() {
    let f = Fixture::new();
    for echo in [1, 2] {
        let mut steps = f.rotated_fast();
        steps.push(f.cancel_fast(echo));
        f.serve_routes(steps, |owner| {
            let next = f.start_fast(owner).unwrap().poll(&f.cancelled).unwrap();
            assert_eq!(next.cancel().is_ok(), echo == 2);
        });
    }
}
