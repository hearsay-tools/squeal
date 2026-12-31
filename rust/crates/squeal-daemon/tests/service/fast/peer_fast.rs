use super::*;
use crate::service::faults::peer_clock::EventClock;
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
    write(&f, "DELETE FROM main.test_file_keys");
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
    let clock = EventClock::start();
    let state = delayed(&f, &mut h);
    clock.advance(100);
    write(&f, "DELETE FROM main.test_file_keys");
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
    clock.advance(100);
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
    let submissions = || f.service.writers.each_ref().map(|w| w.stats().submitted);
    let before = submissions();
    let result = f.service.peer_fast(
        &f.settings,
        h,
        input,
        end(),
        || panic!("early win"),
        |_, _| unreachable!(),
    );
    assert_eq!(result.err(), Some(why));
    assert_eq!(before, submissions());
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

// A successful job drops its captures after COMMIT, outside SQL. Keep
// accepting submissions, but do not start the next FIFO entry until released.
fn pause_main(f: &Fixture, h: &Hook) -> mpsc::SyncSender<()> {
    struct Pause(mpsc::Receiver<()>);
    impl Drop for Pause {
        fn drop(&mut self) {
            // A timeout also disconnects the test's checked send.
            let _ = self.0.recv_timeout(Duration::from_secs(5));
        }
    }
    let (release, rx) = mpsc::sync_channel(1);
    let pause = Pause(rx);
    let id = key(f, h).identity().worktree_id.clone();
    let job = Job::new(id, Priority::Edit, move |_| {
        let _keep = &pause;
        Ok(())
    });
    drop(f.service.writers[0].submit(job).unwrap());
    release
}

fn arriving_engine(f: &Fixture, h: &Hook) -> (String, mpsc::SyncSender<()>) {
    // Queue the second pause behind history's retirement fence but before
    // Journal::start can enqueue the arriving engine's own Main fence.
    let writer = &f.service.writers[0];
    thread::scope(|scope| {
        let retire = pause_main(f, h);
        let baseline = writer.stats();
        let start = scope.spawn(|| f.register());
        wait(|| writer.stats().submitted > baseline.submitted);
        let release = pause_main(f, h);
        let queued = writer.stats().submitted;
        retire.send(()).unwrap();
        let id = start.join().unwrap();
        wait(|| writer.stats().submitted > queued);
        // Only retirement has crossed the writer. The engine cannot submit
        // its ledger registration until this second fence completes.
        assert_eq!(writer.stats().fences, baseline.fences + 1);
        assert_eq!(writer.stats().submitted, queued + 1);
        (id, release)
    })
}

#[test]
fn retired_epoch_and_arriving_engine_cannot_resume_fast() {
    let mut h = main(false);
    let f = registered(&h);
    stopped(&f);
    write(&f, PENDING);
    let state = delayed(&f, &mut h);
    let before = prior(&f, &h);
    let original_turn = turn(&f, &h);
    let mut stale = h.clone();
    let other = delayed(&f, &mut stale);
    // 032-383: the clone exits with its last History. A sibling History used
    // after this root's last use keeps it, with no engine or background
    // write to disturb the submission counts; expire this root alone.
    let last = Instant::now();
    thread::sleep(Duration::from_millis(50));
    let mut sibling = f.settings.clone();
    crate::service::faults::repo::git(
        &sibling.root,
        &["worktree", "add", "-q", "--detach", "../sibling"],
    );
    sibling.root = sibling.root.parent().unwrap().join("sibling");
    let mut first = h.clone();
    if let Action::Prepare(p) = &mut first.action {
        p.generation = None;
    }
    HistoryAccess(&f.service)
        .admit(
            &sibling,
            &first,
            HistoryRequest::Prepare(None),
            end(),
            |_| Ok(squeal_json::Value::Null),
        )
        .unwrap();
    f.service.tick(last + Duration::from_secs(60));
    assert!(!f.service.registry.lock().unwrap().stopping);
    reject(&f, &stale, Input::Resume(other), Refusal::Conflict);
    let bindings = f.service.registry.lock().unwrap().bindings();
    assert!(bindings.iter().all(|b| !matches!(
        b,
        crate::service::hooks::Active::History(h) if h.settings.root == f.settings.root
    )));
    let mut next = h.clone();
    let fresh = delayed(&f, &mut next);
    reject(&f, &h, Input::Resume(state), Refusal::Conflict);

    let (id, release) = arriving_engine(&f, &h);
    reject(&f, &next, Input::Resume(fresh), Refusal::Conflict);
    assert!(before == prior(&f, &h));
    assert!(original_turn == turn(&f, &h));
    let registry = &f.service.registry;
    let engine = registry
        .lock()
        .unwrap()
        .active(&f.settings.root, &id, end())
        .unwrap();
    let Prior::Expected(stamp) = before else {
        unreachable!()
    };
    // A redirect would have enrolled this consumer in the engine's book.
    let route = receipts::Route {
        server: f.service.server.clone(),
        root: f.settings.root.to_str().unwrap().into(),
        registration: id,
    };
    let consumer = Hook {
        session: h.session,
        agent: h.agent,
        harness: h.harness,
        action: stamp.generation,
    };
    assert_eq!(
        engine.book.resolve(&route, &consumer).err(),
        Some(receipts::Error::Stale)
    );
    release.send(()).unwrap();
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
            Input::Start(stamp, None),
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
