use super::*;

#[test]
fn a_quiet_wait_does_not_invalidate_an_unrelated_private_wake() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let mut f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let ready = Poll::new(&s);
    let id = &ready.stamp.consumer().key().identity().worktree_id;
    let key = consumers::Key::new(id, "another", "main").unwrap();
    let other = write(&f, move |tx| {
        consumers::open_at_stop(tx, &key, &consumers::Facts::new(2, Harness::ClaudeCode))
    })
    .unwrap();
    let mut hook = s.hook(s.wait());
    hook.session = "another".into();
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.generation = Some(other.generation().clone());
    sql(&f, RED);
    let scratch = f.service.scratch.clone();
    let settings = f.settings.clone();
    let _dir = std::mem::replace(&mut f._tmp, tempfile::tempdir().unwrap());
    drop(f);

    let lock = waiter_lock::acquire(&scratch, other.key())
        .unwrap()
        .unwrap();
    let stamp = writer::snapshot(&scratch, StoreKind::Main, |tx| other.turn_stamp(tx)).unwrap();
    let select = |stamp: &consumers::TurnStamp, hook| {
        stamp
            .select_history_idle(&scratch, &settings.root, &ready.policy, hook, ready.news_by)
            .unwrap()
    };
    assert_eq!(select(&ready.stamp, &ready.hook), Break(()));
    let mut private =
        receipts::Private::<Continuation>::open(&scratch, &settings.root, end()).unwrap();
    let (pin, id) = private
        .with_call(&settings, &ready.hook, Some(&ready.stamp), |ctx| {
            let Break(Reply::Answer {
                report: Some(id),
                answer: Answer::Wake(_),
                ..
            }) = ctx.history_idle(&ready.hook, ready.news_by, || true)?
            else {
                panic!("expected a wake")
            };
            Ok((ctx.pins.as_ref().unwrap().1.clone(), id))
        })
        .unwrap();
    let suspended = private.suspend(pin, id.clone()).unwrap();
    // Any intervening lifetime acquisition, even without SQL writes, would
    // make the next verdict fail (142). There is no service or owner here.
    for _ in 0..2 {
        assert_eq!(select(&stamp, &hook), Continue(Duration::from_millis(250)));
    }
    let paid = suspended
        .verdict(
            &id,
            true,
            hooks::now().unwrap(),
            end(),
            |_, _, _, _| unreachable!(),
        )
        .unwrap();
    assert!(paid.is_some());
    writer::snapshot(&scratch, StoreKind::Main, |tx| {
        assert!(stamp.current(tx)?);
        assert!(!ready.stamp.current(tx)?);
        assert_eq!(
            ready
                .stamp
                .consumer()
                .view(tx)?
                .told(1)
                .unwrap()
                .fingerprint
                .as_deref(),
            Some("A")
        );
        Ok(())
    })
    .unwrap();
    lock.release(false).unwrap();
    waiter_lock::remove(&scratch, other.key()).unwrap();
}
