use super::*;
use crate::waiter_lock;

#[test]
fn quiet_does_not_need_lifetime_or_release_waiter() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let hook = s.hook(s.wait());
    let (c, stamp) = s.read(|tx, c| Ok((c.clone(), c.turn_stamp(tx)?)));
    let scratch = &f.service.scratch;
    let lock = waiter_lock::acquire(scratch, c.key()).unwrap().unwrap();
    let before = s.contact();
    let news_by = Instant::now() + Duration::from_secs(49);
    assert_eq!(
        stamp
            .select_history_idle(
                scratch,
                &f.settings.root,
                &squeal_policy::load_policy(&f.settings.root),
                &hook,
                news_by
            )
            .unwrap(),
        Continue(Duration::from_millis(250))
    );
    assert_eq!(before, s.contact());
    assert!(waiter_lock::acquire(scratch, c.key()).unwrap().is_none());
    lock.release(false).unwrap();
}
