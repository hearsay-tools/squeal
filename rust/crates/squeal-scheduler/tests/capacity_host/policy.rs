//! The policy's contract cases, named by what they protect.

use squeal_scheduler::capacity::host::*;
use std::collections::VecDeque;

pub(super) const T: i64 = 1_800_000_000_000;

pub(super) struct Readings(VecDeque<Option<f64>>);
impl TreeCpu for Readings {
    fn read(&mut self) -> Option<f64> {
        self.0.pop_front().flatten()
    }
    fn reset(&mut self) {}
}
impl HostCpu for Readings {
    fn read(&mut self) -> Option<f64> {
        self.0.pop_front().flatten()
    }
}
pub(super) fn src(v: &[Option<f64>]) -> Option<Box<Readings>> {
    Some(Box::new(Readings(v.iter().copied().collect())))
}

pub(super) fn config(id: &str, slots: usize) -> Config {
    Config {
        id: id.into(),
        host_slots: slots,
        cpus: 8,
        background_share: 0.75,
        project: None,
        log: true,
    }
}
fn no_tree(c: Config) -> Pool {
    Pool::new(c, None, None, T)
}
pub(super) fn ask(want: usize, least: usize, kind: Kind) -> Ask {
    Ask {
        want,
        lane: Lane::Fast,
        least,
        kind,
    }
}
pub(super) fn mark(id: &str, want: usize, grant: usize, since: Option<i64>) -> Mark {
    Mark {
        id: id.into(),
        want,
        grant,
        since,
        slow: false,
        least: 1,
        project: None,
        cores: None,
        background: None,
    }
}
fn demand(id: &str, want: usize, since: Option<i64>) -> Demand {
    mark(id, want, 0, since).demand()
}
/// A look whose caller finds `free` permits, writing the mark successfully.
pub(super) fn take(pool: &mut Pool, a: Ask, marks: &[Mark], free: usize, now: i64) -> Settled {
    let plan = pool.look(a, marks, now).unwrap();
    let taken = free.min(plan.seek + plan.reserve);
    let kept = plan.keep(taken);
    pool.settle(plan, kept, |_| Ok::<_, ()>(())).unwrap()
}

#[test]
fn fair_shares_fill_the_ceiling_five_and_four() {
    let s = fair_shares(9, &[demand("a", 9, None), demand("b", 9, None)]);
    assert_eq!((s["a"], s["b"]), (5, 4));
    let s = fair_shares(9, &[demand("b", 9, Some(T)), demand("a", 9, None)]);
    assert_eq!((s["a"], s["b"]), (4, 5), "the waiter gets the remainder");
    let s = fair_shares(4, &[demand("n", 9, Some(T)), demand("m", 9, Some(T))]);
    assert_eq!((s["m"], s["n"]), (2, 2));
    let s = fair_shares(3, &[demand("n", 9, Some(T)), demand("m", 9, Some(T))]);
    assert_eq!((s["m"], s["n"]), (2, 1), "a tie goes by id");
}

#[test]
fn a_slow_waiter_follows_every_fast_one() {
    let mut slow = demand("a", 9, Some(T - 9_000));
    slow.slow = true;
    let s = fair_shares(3, &[slow, demand("z", 9, Some(T))]);
    assert_eq!((s["z"], s["a"]), (2, 1));
}

#[test]
fn a_project_shares_its_cap_and_least_raises_from_juniors() {
    let mut a = demand("a", 5, None);
    let mut b = demand("b", 5, None);
    a.project = Some(Project {
        id: "/r".into(),
        slots: 3,
    });
    b.project = a.project.clone();
    let s = fair_shares(8, &[a, b, demand("c", 8, None)]);
    assert_eq!((s["a"], s["b"], s["c"]), (2, 1, 5));
    let mut senior = demand("a", 4, Some(T - 2));
    senior.least = 3;
    let s = fair_shares(
        6,
        &[senior, demand("b", 4, Some(T - 1)), demand("c", 4, Some(T))],
    );
    assert_eq!((s["a"], s["b"], s["c"]), (3, 2, 1));
}

#[test]
fn a_reserve_that_leaves_fewer_than_least_closes_all_and_keeps_the_age() {
    let mut pool = no_tree(config("a", 4));
    let w = [mark("w", 1, 0, Some(T - 10_000))];
    let plan = pool.look(ask(2, 2, Kind::Checkpoint), &w, T).unwrap();
    assert_eq!(
        (plan.target, plan.seek, plan.reserve, plan.fewest),
        (2, 2, 1, 2)
    );
    assert_eq!(plan.keep(2), 0, "two free, one kept for the senior waiter");
    assert_eq!(plan.keep(3), 2);
    let s = pool.settle(plan, 0, |_| Ok::<_, ()>(())).unwrap();
    assert_eq!(
        (
            s.lease,
            s.mark.want,
            s.mark.grant,
            s.mark.since,
            s.mark.least
        ),
        (None, 2, 0, Some(T), 2)
    );
    let again = take(&mut pool, ask(2, 2, Kind::Checkpoint), &w, 2, T + 4_000);
    assert_eq!(
        (again.grant, again.mark.since),
        (0, Some(T)),
        "the wait keeps its age"
    );
}

#[test]
fn a_failed_mark_write_restores_the_wait_and_drops_the_lease() {
    let mut pool = no_tree(config("a", 2));
    let first = take(&mut pool, ask(1, 1, Kind::Checkpoint), &[], 0, T);
    assert_eq!(first.mark.since, Some(T));
    let plan = pool
        .look(ask(1, 1, Kind::Checkpoint), &[], T + 1_000)
        .unwrap();
    let kept = plan.keep(1);
    assert_eq!(kept, 1);
    assert_eq!(pool.settle(plan, kept, |_| Err("disk")), Err("disk"));
    assert_eq!(pool.mark(), Some(&first.mark));
    assert!(!pool.ticking());
    let next = take(&mut pool, ask(1, 1, Kind::Checkpoint), &[], 0, T + 2_000);
    assert_eq!(
        next.mark.since,
        Some(T),
        "the original wait survives the failure"
    );
}

#[test]
#[should_panic(expected = "stale plan")]
fn a_plan_older_than_the_last_look_cannot_settle() {
    let mut pool = no_tree(config("a", 2));
    let old = pool.look(ask(1, 1, Kind::Checkpoint), &[], T).unwrap();
    let _new = pool.look(ask(1, 1, Kind::Checkpoint), &[], T).unwrap();
    let _ = pool.settle(old, 0, |_| Ok::<_, ()>(()));
}

#[test]
fn a_project_cap_below_least_is_the_permanent_most_not_contention() {
    let mut c = config("a", 7);
    c.project = Some(Project {
        id: "/r".into(),
        slots: 3,
    });
    let mut pool = no_tree(c.clone());
    assert_eq!(pool.most(), 3);
    let s = take(&mut pool, ask(5, 4, Kind::Checkpoint), &[], 7, T);
    assert_eq!(s.grant, 3, "least 4 stops at the cap");
    let mut busy = no_tree(c);
    let mut peer = mark("b", 2, 2, None);
    peer.project = Some(Project {
        id: "/r".into(),
        slots: 3,
    });
    let refused = take(&mut busy, ask(5, 4, Kind::Backlog), &[peer], 7, T);
    assert_eq!(
        (refused.grant, busy.refusal(), busy.most()),
        (0, Some(Refusal::Share), 3)
    );
}

#[test]
fn quiet_demand_is_written_on_change_and_every_five_seconds() {
    let mut pool = no_tree(config("a", 8));
    assert!(
        matches!(pool.expect_backlog(6, T), Some(Update::Write(m)) if m.want == 6 && m.grant == 0)
    );
    assert_eq!(pool.expect_backlog(6, T + 4_999), None);
    assert!(pool.expect_backlog(6, T + 5_000).is_some());
    assert_eq!(pool.expect_backlog(0, T + 5_001), Some(Update::Clear));
    assert_eq!(pool.expect_backlog(0, T + 9_000), None);
}

#[test]
fn a_waiter_is_forgotten_thirty_seconds_after_its_last_look() {
    let mut pool = no_tree(config("a", 1));
    assert_eq!(
        take(&mut pool, ask(1, 1, Kind::Checkpoint), &[], 0, T)
            .mark
            .since,
        Some(T)
    );
    let later = take(&mut pool, ask(1, 1, Kind::Checkpoint), &[], 0, T + 29_999);
    assert_eq!(later.mark.since, Some(T));
    let gone = take(
        &mut pool,
        ask(1, 1, Kind::Checkpoint),
        &[],
        0,
        T + 29_999 + 30_000,
    );
    assert_eq!(gone.mark.since, Some(T + 59_999), "a new wait");
}

#[test]
fn marks_are_fresh_for_thirty_wall_clock_seconds() {
    assert!(fresh(T, T + 29_999));
    assert!(!fresh(T, T + 30_000));
}
