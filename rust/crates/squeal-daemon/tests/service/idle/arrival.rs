use super::*;

fn session(f: &Fixture) -> Session<'_> {
    Session {
        f,
        registration: String::new(),
        who: Hook {
            session: "s".into(),
            agent: "main".into(),
            harness: Harness::ClaudeCode,
            action: open(&f.service, &f.settings),
        },
    }
}

fn bind(s: &Session<'_>, hook: &Hook, state: IdleResume) -> WaitId {
    let id = &s.registration;
    let mut won = false;
    let Break(value) =
        s.f.service
            .peer_idle(
                &s.f.settings,
                hook,
                IdleInput::Resume(state),
                Some(id),
                end(),
                || {
                    won = true;
                    true
                },
                |route, reply| {
                    assert!(matches!(route, Some(Route::Engine(ref selected)) if selected == id));
                    Ok(reply.encode()?)
                },
            )
            .unwrap()
    else {
        panic!("a live wait cannot return to history")
    };
    assert!(won);
    pending(Reply::decode(&value).unwrap())
}

#[test]
fn linked_arrival_stays_historical_then_first_local_pending_binds_the_original_deadline() {
    let f = Fixture::new();
    let mut s = session(&f);
    let hook = s.hook(s.wait());
    // Force the durable stamp to differ from the new engine's receipt turn.
    peer(&f, &hook, None, |ctx| {
        hooks::drive::immediate(ctx, settlement::Action::Prompt, |_| Ok(true)).map(|_| ())
    })
    .unwrap();
    let input = start(&s, &hook);
    let expiry = input.expiry();
    let state = delayed(&s, &hook, input);
    let mut linked = f.settings.clone();
    repo::git(
        &linked.root,
        &["worktree", "add", "-q", "--detach", "../other"],
    );
    linked.root = linked.root.parent().unwrap().join("other");
    f.service.register(linked, None, end()).unwrap();
    let state = delayed(&s, &hook, IdleInput::Resume(state));
    let cancelled = delayed(&s, &hook, start(&s, &hook));
    s.registration = f.register();
    let result = f.service.peer_idle(
        &f.settings,
        &hook,
        IdleInput::Resume(cancelled),
        Some(&s.registration),
        end(),
        || false,
        |_, _| unreachable!(),
    );
    assert!(matches!(result, Err(Refusal::Conflict)));
    // A cancelled handoff cannot occupy the sole 127 slot.
    let token = bind(&s, &hook, state);
    let mut rotated = None;
    f.service
        .event(&f.settings.root, &s.registration, &hook, end(), |ctx, _| {
            let pin = &ctx.pins.as_ref().unwrap().1;
            let poll = ctx.book.poll(pin, &token).unwrap();
            assert_eq!(poll.deadline(), expiry);
            rotated = Some(ctx.book.defer(poll).unwrap());
            Ok(Miss)
        })
        .unwrap();
    let next = pending(s.call(Action::Poll(rotated.unwrap())).unwrap());
    let old = s.registration.clone();
    f.service.unregister(&f.settings.root, &old, end()).unwrap();
    s.registration = f.register();
    assert_ne!(s.registration, old);
    assert!(matches!(s.call(Action::Poll(next)), Err(Refusal::Conflict)));
}

#[test]
fn changed_turn_or_policy_before_first_engine_cannot_bind() {
    for change_policy in [false, true] {
        let f = Fixture::new();
        let s = session(&f);
        let hook = s.hook(s.wait());
        let state = delayed(&s, &hook, start(&s, &hook));
        if change_policy {
            fs::write(
                f.settings.root.join("squeal.config.json"),
                r#"{"stop":{"waitMs":10}}"#,
            )
            .unwrap();
        } else {
            peer(&f, &hook, None, |ctx| {
                hooks::drive::immediate(ctx, settlement::Action::Prompt, |_| Ok(true)).map(|_| ())
            })
            .unwrap();
        }
        let id = f.register();
        let result = f.service.peer_idle(
            &f.settings,
            &hook,
            IdleInput::Resume(state),
            Some(&id),
            end(),
            || panic!("claim before comparison"),
            |_, _| unreachable!(),
        );
        assert!(matches!(result, Err(Refusal::Conflict)));
    }
}

#[test]
fn replacement_during_win_cannot_get_a_wait_on_either_engine() {
    let f = Fixture::new();
    let s = session(&f);
    let hook = s.hook(s.wait());
    let state = delayed(&s, &hook, start(&s, &hook));
    let id = f.register();
    let result = f.service.peer_idle(
        &f.settings,
        &hook,
        IdleInput::Resume(state),
        Some(&id),
        end(),
        || {
            f.service.unregister(&f.settings.root, &id, end()).unwrap();
            assert_ne!(id, f.register());
            true
        },
        |_, _| unreachable!(),
    );
    assert!(matches!(result, Err(Refusal::Conflict)));
}

#[test]
fn bound_poll_still_requires_the_original_policy() {
    let f = Fixture::new();
    let mut s = session(&f);
    let hook = s.hook(s.wait());
    let state = delayed(&s, &hook, start(&s, &hook));
    s.registration = f.register();
    let wait = bind(&s, &hook, state);
    // The engine may be reading its settings for the first time. A plain write
    // empties the file first, and a start that reads it empty ends the engine.
    let next = f.settings.root.with_file_name("next.json");
    fs::write(&next, r#"{"stop":{"waitMs":10}}"#).unwrap();
    fs::rename(next, f.settings.root.join("squeal.config.json")).unwrap();
    let answer = s.call(Action::Poll(wait)).map(|r| r.encode().unwrap());
    assert!(matches!(answer, Err(Refusal::Conflict)), "{answer:?}");
}
