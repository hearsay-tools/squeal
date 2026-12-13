use super::*;
use squeal_daemon::invocation::native::Error;
use std::sync::atomic::Ordering;

pub(super) fn id() -> String {
    "ed".repeat(16)
}
fn wake() -> H {
    held(1, Answer::Wake("awake".into()))
}
impl Fixture {
    pub(super) fn engine(&self, action: Action) -> Request {
        Request::Hook {
            root: self.settings.root.clone(),
            registration: id(),
            hook: Hook { action, ..wait() },
        }
    }
}

#[test]
fn engine_polls_and_votes_on_tag_nine_with_the_original_identity() {
    let f = Fixture::new();
    let (action, ack) = vote(true);
    let steps = vec![
        (f.admit(Some(id())), pending(1)),
        (f.engine(Action::Poll(token(1))), wake()),
        (f.engine(action), ack),
    ];
    f.serve(steps, |owner| {
        let first = f
            .client(Target::Ready(owner))
            .admit(Some(id()), expected(), wait(), &f.cancelled)
            .unwrap();
        assert!(first.route() == &Route::Engine(id()));
        let offer = first.poll(&f.cancelled).unwrap();
        assert!(offer.reply() == &wake());
        assert!(offer.verdict(true, &f.cancelled).unwrap());
    });
}

#[test]
fn neither_tag_can_change_event_family_or_unpinned_expected_generation_on_poll() {
    let f = Fixture::new();
    for engine in [None, Some(id())] {
        for bad in [
            held(1, Answer::Block("wrong event".into())),
            held(2, Answer::Wake("foreign".into())),
        ] {
            let poll = Action::Poll(token(1));
            let req = if engine.is_some() {
                f.engine(poll)
            } else {
                f.history(poll)
            };
            let steps = vec![(f.admit(engine.clone()), pending(1)), (req, bad)];
            f.serve(steps, |owner| {
                let first = f
                    .client(Target::Ready(owner))
                    .admit(engine.clone(), expected(), wait(), &f.cancelled)
                    .unwrap();
                assert!(matches!(first.poll(&f.cancelled), Err(Error::Invalid)));
            });
        }
    }
}

#[test]
fn stalled_rotation_abandons_only_the_original_token() {
    let f = Fixture::new();
    let steps = vec![
        (f.admit(None), pending(1)),
        (f.history(Action::Poll(token(1))), pending(1)),
        (f.history(Action::Cancel(token(1))), H::Cancelled(token(1))),
    ];
    f.serve(steps, |owner| {
        let first = f
            .client(Target::Ready(owner))
            .admit(None, expected(), wait(), &f.cancelled)
            .unwrap();
        assert!(first.poll(&f.cancelled).is_err());
    });
}

#[test]
fn cancellation_or_a_delay_beyond_the_original_budget_does_not_poll() {
    let f = Fixture::new();
    for cancel in [false, true] {
        let steps = vec![
            (
                f.admit(None),
                H::Pending {
                    wait: token(1),
                    retry_ms: 1000,
                },
            ),
            (f.history(Action::Cancel(token(1))), H::Cancelled(token(1))),
        ];
        f.serve(steps, |owner| {
            let mut client = f.client(Target::Ready(owner));
            if !cancel {
                client.deadline = Instant::now() + Duration::from_millis(800);
            }
            let first = client
                .admit(None, expected(), wait(), &f.cancelled)
                .unwrap();
            f.cancelled.store(cancel, Ordering::Release);
            let err = first.poll(&f.cancelled).err().unwrap();
            assert_eq!(
                err,
                if cancel {
                    Error::Cancelled
                } else {
                    Error::Expired
                }
            );
        });
    }
}

#[test]
fn first_answer_allows_held_owed_renewal_but_never_retargets_a_paired_generation() {
    let f = Fixture::new();
    let prompt = prepare(Event::Prompt { interactive: true });
    let renewal = held(2, Answer::Context("again".into()));
    for paired in [true, false] {
        let mut hook = prompt.clone();
        let prior = if paired {
            let Action::Prepare(p) = &mut hook.action else {
                panic!()
            };
            p.generation = Some(generation(1));
            Prior::Paired
        } else {
            expected()
        };
        let req = f.native(
            Operation::Admit {
                engine: None,
                prior: prior.clone(),
            },
            hook.clone(),
        );
        let mut steps = vec![(req, renewal.clone())];
        if !paired {
            let (action, ack) = vote(false);
            steps.push((f.history(action), ack));
        }
        f.serve(steps, |owner| {
            let result = f
                .client(Target::Ready(owner))
                .admit(None, prior, hook, &f.cancelled);
            if paired {
                assert!(result.is_err());
                return;
            }
            let offer = result.unwrap();
            assert!(offer.reply() == &renewal);
            f.cancelled.store(true, Ordering::Release);
            assert!(!offer.verdict(true, &f.cancelled).unwrap());
        });
    }
}

#[test]
fn a_replacement_desk_never_receives_the_original_vote() {
    let f = Fixture::new();
    let guard = ServerGuard::acquire(&f.scratch).unwrap();
    let steps = vec![(f.admit(None), Route::History(epoch()), wake())];
    let script = Arc::new(Script(Mutex::new(steps.into())));
    let bind = || Server::bind(&f.scratch, guard.lifetime_file(), script.clone()).unwrap();
    let server = bind();
    server.ready();
    let owner = socket::ping(&f.scratch, by()).unwrap();
    let offer = f
        .client(Target::Ready(owner.clone()))
        .admit(None, expected(), wait(), &f.cancelled)
        .unwrap();
    server.close().unwrap();
    let replacement = bind();
    replacement.ready();
    assert_ne!(replacement.incarnation(), owner.incarnation);
    assert!(matches!(
        offer.verdict(true, &f.cancelled),
        Err(Error::Transport(_))
    ));
    replacement.close().unwrap();
    assert!(script.0.lock().unwrap().is_empty());
}

#[test]
fn wrong_clone_anchor_or_pong_and_pre_cancelled_call_never_dispatch() {
    let f = Fixture::new();
    let other = Fixture::new();
    f.serve(vec![], |owner| {
        let attempt = |c: Client| assert!(c.admit(None, expected(), wait(), &f.cancelled).is_err());
        let mut c = f.client(Target::Ready(owner.clone()));
        c.anchor = other.settings.root.clone();
        attempt(c);
        let mut p = owner.clone();
        p.clone_id = other.scratch.clone_id().into();
        attempt(f.client(Target::Ready(p)));
        let mut p = owner.clone();
        p.lifecycle = socket::Lifecycle::Starting;
        attempt(f.client(Target::Ready(p)));
        f.cancelled.store(true, Ordering::Release);
        attempt(f.client(Target::Ready(owner)));
    });
}

#[test]
fn a_held_silent_poll_cannot_bypass_the_original_codex_child_generation() {
    let f = Fixture::new();
    let hook = Hook {
        harness: Harness::Codex,
        agent: "child".into(),
        ..prepare(Event::SubagentStop {
            active: true,
            fork: false,
        })
    };
    let prior = Prior::Expected(Stamp {
        generation: generation(1),
        turn: 123,
        leave: Some(socket::native::Leave {
            at: 77,
            nonce: "ef".repeat(16),
        }),
    });
    let admit = f.native(
        Operation::Admit {
            engine: Some(id()),
            prior: prior.clone(),
        },
        hook.clone(),
    );
    let poll = Request::Hook {
        root: f.settings.root.clone(),
        registration: id(),
        hook: Hook {
            action: Action::Poll(token(1)),
            ..hook.clone()
        },
    };
    f.serve(
        vec![(admit, pending(1)), (poll, held(2, Answer::Silent))],
        |owner| {
            let first = f
                .client(Target::Ready(owner))
                .admit(Some(id()), prior, hook, &f.cancelled)
                .unwrap();
            assert!(matches!(first.poll(&f.cancelled), Err(Error::Invalid)));
        },
    );
}

#[test]
fn an_unconfirmed_control_is_not_a_vote_and_never_repeats() {
    let f = Fixture::new();
    let (action, _) = vote(true);
    let steps = vec![(f.admit(None), wake()), (f.history(action), H::Miss)];
    f.serve(steps, |owner| {
        let first = f
            .client(Target::Ready(owner))
            .admit(None, expected(), wait(), &f.cancelled)
            .unwrap();
        assert!(matches!(
            first.verdict(true, &f.cancelled),
            Err(Error::Invalid)
        ));
    });
}
