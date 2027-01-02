//! A lost ticket is neither cancellation nor proof that contact was saved.
use super::*;
use crate::socket::native::{Operation, Reply as Native, Stamp};

fn active() -> Case {
    let case = Case::new();
    // Its first look at the tree writes results too, and a write in between is a conflict.
    let service = &case.f.service;
    let engine = service
        .registry
        .lock()
        .unwrap()
        .active(&case.f.settings.root, &case.id, end());
    let handle = engine.unwrap().handle.clone();
    wait(|| handle.last().is_ok_and(|o| o.ready || o.retrying));
    case.step(batch().action, |ctx, _| {
        assert_eq!(immediate(ctx, Write::Prompt, |_| Ok(true))?, Applied::Done);
        Ok(Miss)
    })
    .unwrap();
    case
}

fn batch() -> Hook {
    let mut hook = prepare("main", None);
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.started_ms = hooks::now().unwrap();
    p.event = Event::PostToolBatch { edited: false };
    hook
}

pub(super) fn preflight(case: &Case, by: Instant) -> Result<Stamp> {
    let op = Operation::EnginePreflight(case.id.clone());
    let hook = batch();
    let value = case.f.service.native(&case.f.settings, &op, &hook, by)?;
    let Native::Prelude {
        stamp: Some(stamp), ..
    } = Native::decode(&op, &hook, &value)?
    else {
        panic!("missing stamp")
    };
    Ok(stamp)
}

fn silent(ctx: &Live<'_>) -> Reply {
    Reply::Answer {
        generation: Some(ctx.pins.as_ref().unwrap().0.generation().clone()),
        report: None,
        answer: Answer::Silent,
    }
}

fn lose(case: &Case, applies: bool) -> mpsc::SyncSender<()> {
    let release = case.f.stall();
    let main = &case.f.service.writers[0];
    let before = main.stats().submitted;
    let result = case.step(batch().action, |ctx, _| {
        let mut b = bundle(ctx, 71);
        b.contact = settlement::Contact::Seen;
        let reply = silent(ctx);
        ctx.deadline = Instant::now() + Duration::from_millis(100);
        reserve(ctx)?
            .ordinary()
            .silent(ctx, b, move |_| Ok(applies), reply)
    });
    assert!(matches!(result, Err(Refusal::Unavailable)));
    assert!(main.stats().submitted > before);
    release
}

#[test]
fn ordinary_preflight_recovers_late_contact_and_guard_miss_without_replay() {
    for applies in [true, false] {
        let case = active();
        let prior = preflight(&case, end()).unwrap();
        let previous = case.revision();
        let release = lose(&case, applies);
        release.send(()).unwrap();
        let after = preflight(&case, end()).unwrap();
        assert!(after == prior);
        assert_eq!(case.revision(), if applies { Some(71) } else { previous });
        let report = offer(&case, 72);
        case.vote(report.clone(), true).unwrap();
        assert_eq!(case.vote(report, true), Err(Refusal::Conflict));
        assert_eq!(case.revision(), Some(72));
    }
}

fn owner(case: &Case) -> (Arc<hooks::Engine>, receipts::Pin) {
    let s = &case.f.service;
    let e = s
        .registry
        .lock()
        .unwrap()
        .active(&case.f.settings.root, &case.id, end())
        .unwrap();
    let (_, p) = restored(s, &e, preflight(case, end()).unwrap().generation);
    (e, p)
}

#[test]
fn interrupted_drain_blocks_reenrollment_until_another_ordinary_entry() {
    let case = active();
    let (e, old) = owner(&case);
    let release = lose(&case, true);
    let by = Instant::now() + Duration::from_millis(100);
    assert!(matches!(preflight(&case, by), Err(Refusal::Unavailable)));
    assert!(Instant::now() >= by);
    assert_eq!(e.book.current(&old), Err(receipts::Error::Stale));
    assert!(matches!(
        e.book.enroll(old.identity().clone()),
        Err(receipts::Error::Busy)
    ));
    assert!(matches!(
        case.step(case.hook.action.clone(), |_, _| panic!("restored early")),
        Err(Refusal::Busy)
    ));
    assert_ne!(case.revision(), Some(71));
    release.send(()).unwrap();
    preflight(&case, end()).unwrap();
    assert_eq!(case.revision(), Some(71));
}

#[test]
fn recovery_excludes_a_second_claim_not_a_sibling_or_its_cancel() {
    let case = active();
    let s = &case.f.service;
    let mut peer = batch();
    peer.session = "other".into();
    resume(s, &case.f.settings, peer.harness, "other");
    let mut token = None;
    s.event(&case.f.settings.root, &case.id, &peer, end(), |ctx, _| {
        let (_, pin) = ctx.pins.as_ref().unwrap();
        token = Some(
            ctx.book
                .wait(pin, receipts::WaitKind::Slow, end(), None)
                .unwrap(),
        );
        Ok(Miss)
    })
    .unwrap();
    let mut linked = case.f.settings.clone();
    repo::git(
        &linked.root,
        &["worktree", "add", "-q", "--detach", "../peer"],
    );
    linked.root = linked.root.parent().unwrap().join("peer");
    let other = s.register(linked.clone(), None, end()).unwrap();
    let other = Operation::EnginePreflight(other["registration"].as_str().unwrap().into());
    resume(s, &linked, peer.harness, "linked");
    let (e, old) = owner(&case);
    let release = lose(&case, true);
    thread::scope(|scope| {
        let winner = scope.spawn(|| preflight(&case, end()));
        wait(|| e.book.current(&old) == Err(receipts::Error::Stale));
        assert!(matches!(preflight(&case, end()), Err(Refusal::Busy)));
        assert!(matches!(
            e.book.wait_stamped_idle(&old, end(), end(), None),
            Err(receipts::Error::Stale)
        ));
        let op = Operation::EnginePreflight(case.id.clone());
        s.native(&case.f.settings, &op, &peer, end()).unwrap();
        let linked_hook = Hook {
            session: "linked".into(),
            ..batch()
        };
        s.native(&linked, &other, &linked_hook, end()).unwrap();
        peer.action = Action::Cancel(token.unwrap());
        s.dispatch(
            Request::Hook {
                root: case.f.settings.root.clone(),
                registration: case.id.clone(),
                hook: peer,
            },
            end(),
        )
        .unwrap();
        release.send(()).unwrap();
        winner.join().unwrap().unwrap();
    });
}

#[test]
fn checked_out_and_parked_waits_keep_their_own_cancel_and_expiry() {
    let case = active();
    let (e, p) = owner(&case);
    let prior = crate::socket::native::Prior::Expected(preflight(&case, end()).unwrap());
    let id = e
        .book
        .wait(&p, receipts::WaitKind::Fast, end(), None)
        .unwrap();
    let poll = e.book.poll(&p, &id).unwrap();
    let release = lose(&case, false);
    release.send(()).unwrap();
    assert!(matches!(preflight(&case, end()), Err(Refusal::Busy)));
    let slow = e
        .book
        .wait(&p, receipts::WaitKind::Slow, end(), None)
        .unwrap();
    let op = Operation::Admit {
        engine: Some(case.id.clone()),
        prior,
    };
    let (_, Reply::Pending { wait: idle, .. }) = native_hook(&case.f, &case.hook, op).unwrap()
    else {
        panic!("lost stamped Idle")
    };
    case.call(Action::Cancel(id), end()).unwrap();
    assert!(matches!(
        e.book.claim(poll, end()),
        Err(receipts::Error::Stale)
    ));
    for first in [slow, idle] {
        let Reply::Pending { wait, .. } = case.call(Action::Poll(first.clone()), end()).unwrap()
        else {
            panic!("lost parked wait")
        };
        assert!(matches!(preflight(&case, end()), Err(Refusal::Busy)));
        assert!(matches!(
            case.call(Action::Cancel(first), end()),
            Err(Refusal::Conflict)
        ));
        case.call(Action::Cancel(wait), end()).unwrap();
    }
    preflight(&case, end()).unwrap();
    assert_eq!(e.book.current(&p), Err(receipts::Error::Stale));

    let (_, next) = owner(&case);
    let short = Instant::now() + Duration::from_millis(50);
    let expired = e
        .book
        .wait(&next, receipts::WaitKind::Slow, short, None)
        .unwrap();
    lose(&case, true).send(()).unwrap();
    assert!(Instant::now() > short);
    preflight(&case, end()).unwrap();
    assert!(matches!(
        case.call(Action::Poll(expired), end()),
        Err(Refusal::Conflict)
    ));
}

#[test]
fn checked_out_slow_and_idle_and_parked_fast_each_block_recovery() {
    let case = active();
    let (e, p) = owner(&case);
    let fast = e
        .book
        .wait(&p, receipts::WaitKind::Fast, end(), None)
        .unwrap();
    let slow = e
        .book
        .wait(&p, receipts::WaitKind::Slow, end(), None)
        .unwrap();
    let idle = e.book.wait_stamped_idle(&p, end(), end(), None).unwrap();
    let slow_poll = e.book.poll(&p, &slow).unwrap();
    let idle_poll = e.book.poll(&p, &idle).unwrap();
    lose(&case, false).send(()).unwrap();
    for id in [fast, slow, idle] {
        assert!(matches!(preflight(&case, end()), Err(Refusal::Busy)));
        case.call(Action::Cancel(id), end()).unwrap();
    }
    preflight(&case, end()).unwrap();
    for poll in [slow_poll, idle_poll] {
        assert!(matches!(e.book.defer(poll), Err(receipts::Error::Stale)));
    }
}

#[path = "recovery_guards.rs"]
mod guards;
#[path = "recovery_news.rs"]
mod news;
