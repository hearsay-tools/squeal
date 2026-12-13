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
}

#[test]
fn first_fast_returns_the_opened_generation_on_immediate_or_deferred_history() {
    let f = Fixture::new();
    for steps in [
        vec![f.first_fast(peer(), opened())],
        vec![
            f.first_fast(Route::Unbound, pending(1)),
            (
                f.observe(Action::Poll(token(1))),
                Route::Unbound,
                pending(2),
            ),
            (f.observe(Action::Poll(token(2))), peer(), opened()),
        ],
    ] {
        f.serve_routes(steps, |owner| {
            let mut call = f.start_fast(owner).unwrap();
            for id in [1, 2] {
                if call.route() == &Route::Unbound {
                    assert!(call.reply() == &pending(id));
                    call = call.poll(&f.cancelled).unwrap();
                }
            }
            assert!(call.route() == &peer() && call.reply() == &opened());
            assert_eq!(call.verdict(true, &f.cancelled), Err(Error::Invalid));
        });
    }
}
