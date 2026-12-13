use super::*;

fn bind(c: &mut Case, hook: &Hook, stamp: Stamp) -> WaitId {
    let first = admit(c, hook, stamp);
    let poll = |id| control(hook, Action::Poll(id));
    let (route, second) = dispatch(c, &poll(first.clone()), Operation::Observe).unwrap();
    assert!(route == Route::Unbound);
    let id = pending(second);
    c.id = c.f.register();
    assert!(matches!(
        dispatch(c, &poll(first), Operation::Observe),
        Err(Refusal::Conflict)
    ));
    let (route, bound) = dispatch(c, &poll(id.clone()), Operation::Observe).unwrap();
    assert!(route == Route::Engine(c.id.clone()));
    let token = pending(bound);
    for spent in [
        poll(id.clone()),
        control(hook, Action::Cancel(id)),
        control(hook, Action::Cancel(token.clone())),
    ] {
        assert!(matches!(
            dispatch(c, &spent, Operation::Observe),
            Err(Refusal::Conflict)
        ));
    }
    token
}

#[test]
fn first_engine_pending_cancels_only_on_tag_nine() {
    let mut c = required(Harness::Codex);
    let (hook, stamp) = peer(&c);
    let token = bind(&mut c, &hook, stamp);
    assert!(c.send(Action::Cancel(token.clone())).unwrap() == Reply::Cancelled(token.clone()));
    assert!(matches!(
        c.send(Action::Poll(token)),
        Err(Refusal::Conflict)
    ));
    assert_eq!(c.state().0.holds, 0);
}

#[test]
#[ignore = "requires paired Node executables"]
fn peer_then_engine_handoff_requests_once_and_accepts_on_the_bound_book() {
    let mut c = live(Harness::ClaudeCode, 10000, RED);
    let (hook, stamp) = peer(&c);
    let token = bind(&mut c, &hook, stamp);
    assert_eq!(Step::slow_calls(), (0, 0));
    c.handoff(hooks::now().unwrap());
    let asked = pending(c.send(Action::Poll(token)).unwrap());
    let report = held(finished(&c, asked));
    c.vote(report.clone(), true);
    assert!(
        c.send(Action::Verdict {
            report,
            accepted: true
        })
        .is_err()
    );
    assert_eq!(Step::slow_calls(), (0, 1));
    let (turn, recorded, _) = c.state();
    assert!(recorded && turn.idle.is_none());
    assert_eq!(turn.holds, 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn peer_spends_name_then_first_engine_pending_binds_once_and_takes_stamped_hold() {
    let mut c = live(Harness::ClaudeCode, 2000, RED);
    c.handoff(hooks::now().unwrap());
    let (hook, stamp) = peer(&c);
    let token = bind(&mut c, &hook, stamp);
    assert_eq!(Step::slow_calls(), (0, 0));
    thread::sleep(Duration::from_millis(2010));
    let Reply::Answer {
        answer: Answer::Block(text),
        ..
    } = c.send(Action::Poll(token)).unwrap()
    else {
        panic!("lost stamped hold")
    };
    assert!(text.as_str().unwrap().contains("after 2 s"));
    assert_eq!(Step::slow_calls(), (0, 0));
    let (turn, recorded, _) = c.state();
    assert!(recorded && turn.idle.is_none());
    assert_eq!(turn.holds, 1);
}

#[test]
fn first_engine_pending_survives_fast_end_in_flight() {
    let mut c = required(Harness::Codex);
    let (hook, stamp) = peer(&c);
    let token = admit(&c, &hook, stamp);
    c.id = c.f.register();
    direct::during_fast_end(c, |c| {
        let (route, reply) = dispatch(c, &control(&hook, Action::Poll(token)), Operation::Observe)?;
        assert!(route == Route::Engine(c.id.clone()));
        Ok(reply)
    });
    assert_eq!(Step::slow_calls(), (0, 0));
}
