use super::*;
use squeal_hooks::Reply;

#[test]
fn service_consumes_only_a_matching_vote_once() {
    let f = Fixture::new();
    let s = &f.service;
    open(s, &f.settings);
    let id = f.register();
    let root = &f.settings.root;
    let mut hook = prepare("main", None);
    let mut held = None;
    s.event(root, &id, &hook, end(), |ctx, _| {
        let (c, p) = ctx.pins.as_ref().unwrap();
        let lease = ctx.book.reserve(p, end()).unwrap();
        held = Some(ctx.book.offer(lease, settlement::Bundle::new(c)).unwrap());
        Ok(Miss)
    })
    .unwrap();
    hook.action = Action::Verdict {
        report: held.unwrap(),
        accepted: false,
    };
    let call = || {
        s.dispatch(
            Request::Hook {
                root: root.clone(),
                registration: id.clone(),
                hook: hook.clone(),
            },
            end(),
        )
    };
    assert!(
        Reply::decode(&call().unwrap())
            .unwrap()
            .matches_control(&hook.action)
    );
    assert_eq!(call(), Err(Refusal::Conflict));
}

#[test]
fn abandon_during_writer_busy_cannot_release_the_writer_or_a_later_held_report() {
    let f = Fixture::new();
    let s = &f.service;
    open(s, &f.settings);
    let id = f.register();
    s.event(
        &f.settings.root,
        &id,
        &prepare("main", None),
        end(),
        |ctx, _| {
            let (c, p) = ctx.pins.as_ref().unwrap();
            let book = ctx.book;
            let lease = book.reserve(p, end()).unwrap();
            let stale = lease.id().clone();
            let release = f.stall();
            let before = s.writers[0].stats().submitted;
            thread::scope(|scope| {
                let writing = scope.spawn(|| {
                    book.immediate(p, c, settlement::Action::RecordWait, end(), |_| Ok(true))
                });
                wait(|| s.writers[0].stats().submitted > before);
                assert!(matches!(
                    book.offer(lease, settlement::Bundle::new(c)),
                    Err(settlement::Error::Busy)
                ));
                book.abandon_preparing(p, &stale);
                assert!(matches!(book.reserve(p, end()), Err(receipts::Error::Busy)));
                release.send(()).unwrap();
                writing.join().unwrap().unwrap();
            });
            let next = book.reserve(p, end()).unwrap();
            book.abandon_preparing(p, &stale);
            let report = book.offer(next, settlement::Bundle::new(c)).unwrap();
            book.abandon_preparing(p, &report);
            let (accepted, _) = book.vote(p, &report, true).unwrap().unwrap();
            book.abandon_preparing(p, &report);
            book.release(accepted).unwrap();
            Ok(Miss)
        },
    )
    .unwrap();
}

#[test]
fn private_terminal_grace_is_not_a_longer_public_wait() {
    let f = Fixture::new();
    let s = &f.service;
    open(s, &f.settings);
    let id = f.register();
    s.event(
        &f.settings.root,
        &id,
        &prepare("main", None),
        end(),
        |ctx, _| {
            let (_, pin) = ctx.pins.as_ref().unwrap();
            let by = Instant::now() + Duration::from_secs(3600);
            let book = ctx.book;
            let kind = receipts::WaitKind::Slow;
            let w = book.wait(pin, kind, by, None).unwrap();
            let poll = book.poll(pin, &w).unwrap();
            assert!(poll.deadline() < by - Duration::from_secs(50));
            book.finish(poll).unwrap();
            let w = book.wait_until(pin, kind, by, None).unwrap();
            let poll = book.poll(pin, &w).unwrap();
            assert_eq!(poll.deadline(), by);
            book.finish(poll).unwrap();
            Ok(Miss)
        },
    )
    .unwrap();
}
