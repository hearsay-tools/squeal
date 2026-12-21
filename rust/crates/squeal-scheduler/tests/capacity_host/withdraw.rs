//! `Pool::withdraw` (032-363 seam): the caller's last explicitly cancelled
//! demand leaves the mark at once instead of after the 30 s forget.

use super::policy::{T, ask, config, mark, src, take};
use squeal_scheduler::capacity::host::*;

fn no_tree() -> Pool {
    Pool::new(config("a", 4), None, None, T)
}

#[test]
fn a_cancelled_waiter_without_a_lease_clears_its_mark() {
    let mut pool = no_tree();
    let held = mark("f", 4, 4, None);
    let refused = take(&mut pool, ask(2, 1, Kind::Checkpoint), &[held], 0, T);
    assert_eq!(refused.grant, 0);
    assert_eq!((refused.mark.want, refused.mark.since), (2, Some(T)));
    assert_eq!(pool.withdraw(T + 5), Some(Update::Clear));
    assert_eq!(pool.mark(), None);
    assert_eq!(pool.withdraw(T + 6), None, "nothing left to withdraw");
    // The next look waits anew from its own time, not the cancelled one's.
    let again = take(&mut pool, ask(1, 1, Kind::Checkpoint), &[], 0, T + 7);
    assert_eq!(again.mark.since, Some(T + 7));
}

#[test]
fn a_lease_keeps_its_wait_and_grant_while_the_pending_want_goes() {
    let mut pool = no_tree();
    let first = take(&mut pool, ask(4, 1, Kind::Checkpoint), &[], 2, T);
    assert_eq!(first.grant, 2);
    assert_eq!(first.mark.since, Some(T), "partly served: it still waits");
    // Its share has 2 more: none is free, so the second tier waits too.
    let refused = take(&mut pool, ask(3, 1, Kind::Checkpoint), &[], 0, T + 10);
    assert_eq!(refused.grant, 0);
    assert_eq!(
        (refused.mark.want, refused.mark.since),
        (7, Some(T)),
        "the lease's 4 and the pending 3"
    );
    let Some(Update::Write(m)) = pool.withdraw(T + 20) else {
        panic!("the lease keeps a mark")
    };
    assert_eq!(
        (m.want, m.grant, m.since),
        (4, 2, Some(T)),
        "pending dropped, the lease's partial service still waits"
    );
    assert!(pool.ticking());
}

#[test]
fn an_edit_and_quiet_demand_survive_a_withdrawal() {
    let mut pool = Pool::new(config("a", 4), src(&[None; 8]).map(|b| b as _), None, T);
    let (edit, _) = pool.running(2, T).unwrap();
    let full = mark("f", 4, 4, None);
    let refused = take(&mut pool, ask(2, 1, Kind::Checkpoint), &[full], 0, T + 1);
    assert_eq!((refused.mark.want, refused.mark.since), (2, Some(T + 1)));
    // A look ends quiet demand (TS `acquire`), so the lane states it after.
    let Some(Update::Write(q)) = pool.expect_backlog(3, T + 1) else {
        panic!("quiet demand writes")
    };
    assert_eq!(q.want, 5, "pending 2 and quiet 3");
    let Some(Update::Write(m)) = pool.withdraw(T + 2) else {
        panic!("the edit keeps a mark")
    };
    assert_eq!((m.want, m.grant, m.since, m.cores), (3, 0, None, Some(2.0)));
    assert!(pool.end(edit, T + 3).is_some());
    assert_eq!(pool.mark().map(|m| m.want), Some(3), "quiet demand stays");
}

#[test]
fn a_closed_pool_withdraws_nothing() {
    let mut pool = no_tree();
    let full = mark("f", 4, 4, None);
    let _ = take(&mut pool, ask(2, 1, Kind::Checkpoint), &[full], 0, T);
    assert_eq!(pool.close(T + 1), Update::Clear);
    assert_eq!(pool.withdraw(T + 2), None);
}
