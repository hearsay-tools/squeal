//! 032-382: an owner loop shaped like the daemon's `Driver::step_at` states
//! the scheduler's quiet demand through the real 365 exchange before and
//! after each step and wakes at its deadline. Injected monotonic clocks.
use squeal_scheduler::capacity::{Admission, Capacity, Exchange, Notice};
use squeal_scheduler::*;

fn file(path: u32) -> Work {
    Work::new(FileId { project: 0, path }, format!("k{path}"), 1, Lane(0))
}

/// One owner step as `step_at`: state, step with real offers, settle,
/// state again, and the wake (the 25 ms drive poll is the caller's).
fn owner(s: &mut Scheduler, a: &mut Admission, now: u64, asks: &mut usize) -> (Step, u64) {
    a.expect_backlog(s.quiet_demand(now).0);
    let mut turn = a.turn(now);
    let step = s.step(now, |ask| {
        *asks += 1;
        turn.offer(ask)
    });
    let active = match &step {
        Step::Start(t) => Some(t.clone()),
        _ => None,
    };
    let decision = turn.finish(active.as_ref());
    let (files, until) = s.quiet_demand(now);
    a.expect_backlog(files);
    let idle = match step {
        Step::Idle(at) => at,
        _ => Some(now),
    };
    let wake = [idle, decision.retry_at, until]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(u64::MAX);
    (step, wake)
}

fn quiet(ex: &mut Exchange, now: u64) -> Vec<usize> {
    ex.poll(now)
        .into_iter()
        .filter_map(|n| match n {
            Notice::Quiet { files, .. } => Some(files),
            Notice::Demand { .. } | Notice::Claimed { .. } => panic!("lease from quiet: {n:?}"),
            _ => None,
        })
        .collect()
}

fn hosted() -> (Capacity, Exchange, Admission, Scheduler) {
    let (capacity, ex) = Capacity::with_host(4.try_into().unwrap(), 2.try_into().unwrap());
    let a = capacity.register().unwrap();
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    for path in 0..5 {
        s.enqueue(0, file(path), Origin::EditCatchUp);
    }
    (capacity, ex, a, s)
}

#[test]
fn the_owner_wakes_at_the_lead_states_once_and_withdraws_when_the_wait_ends() {
    let (capacity, mut ex, mut a, mut s) = hosted();
    let mut asks = 0;
    let (_, wake) = owner(&mut s, &mut a, 0, &mut asks);
    assert_eq!(wake, 90_000, "the lead, not the wait's end at 120 s");
    assert!(quiet(&mut ex, 0).is_empty());
    let woken = ex.stats().wakes;
    // 25 ms polls before the lead and inside it: one notice, one wake.
    for now in (25..90_000).step_by(25) {
        assert_eq!(owner(&mut s, &mut a, now, &mut asks).1, 90_000);
    }
    assert!(quiet(&mut ex, 89_999).is_empty());
    assert_eq!(ex.stats().wakes, woken);
    for now in (90_000..120_000).step_by(25) {
        assert_eq!(owner(&mut s, &mut a, now, &mut asks).1, 120_000);
    }
    assert_eq!(quiet(&mut ex, 119_999), [5]);
    assert_eq!(ex.stats().wakes, woken + 1);
    assert_eq!(asks, 0, "held catch-up asks nothing while it waits");
    assert_eq!(capacity.usage().local, 0);
    // The wait ends: the step withdraws the statement it replaces with a
    // real demand, in that same step.
    let (step, _) = owner(&mut s, &mut a, 120_000, &mut asks);
    assert!(
        matches!(step, Step::Idle(_)),
        "pending until the agent looks"
    );
    let notices = ex.poll(120_000);
    assert!(notices.contains(&Notice::Quiet {
        root: a.root(),
        files: 0
    }));
    assert!(notices.iter().any(|n| matches!(n, Notice::Demand { .. })));
}

#[test]
fn an_edit_in_the_lead_withdraws_at_once_and_moves_the_wake() {
    let (_capacity, mut ex, mut a, mut s) = hosted();
    let mut asks = 0;
    owner(&mut s, &mut a, 100_000, &mut asks);
    assert_eq!(quiet(&mut ex, 100_000), [5]);
    s.enqueue(100_010, file(9), Origin::EditCatchUp);
    let (_, wake) = owner(&mut s, &mut a, 100_010, &mut asks);
    assert_eq!(wake, 190_010);
    assert_eq!(quiet(&mut ex, 100_010), [0]);
    owner(&mut s, &mut a, 190_010, &mut asks);
    assert_eq!(quiet(&mut ex, 190_010), [6]);
    // A release (a named wait or a commit) ends it in the same step, and the
    // backlog's real demand replaces it.
    s.release_catch_up(None);
    let (step, _) = owner(&mut s, &mut a, 190_020, &mut asks);
    assert!(
        matches!(step, Step::Idle(_)),
        "pending until the agent looks"
    );
    let notices = ex.poll(190_020);
    assert!(notices.contains(&Notice::Quiet {
        root: a.root(),
        files: 0
    }));
    assert_eq!(asks, 1);
}

#[test]
fn a_remote_tier_states_quiet_but_never_asks_or_leases_locally() {
    let (capacity, mut ex, mut a, mut s) = hosted();
    s.refresh_routes(|_| (Placement::Remote(Some(2)), Placement::Local));
    let mut asks = 0;
    owner(&mut s, &mut a, 95_000, &mut asks);
    assert_eq!(quiet(&mut ex, 95_000), [5]);
    let (step, _) = owner(&mut s, &mut a, 120_000, &mut asks);
    let Step::Start(tier) = step else {
        panic!("{step:?}")
    };
    assert_eq!(tier.allocation, Allocation::Remote(Some(2)));
    assert_eq!(asks, 0, "no local offer for a remote tier");
    assert_eq!(quiet(&mut ex, 120_000), [0]);
    assert_eq!(capacity.usage().local, 0);
    assert_eq!(ex.stats().generations, 0);
}

#[test]
fn retirement_ends_the_statement_and_clone_only_states_nothing() {
    let (_capacity, mut ex, mut a, mut s) = hosted();
    let root = a.root();
    let mut asks = 0;
    owner(&mut s, &mut a, 100_000, &mut asks);
    assert_eq!(quiet(&mut ex, 100_000), [5]);
    drop(a);
    assert_eq!(ex.poll(100_001), [Notice::Retired { root }]);
    assert_eq!(ex.poll(100_002), []);
    // Clone-only: the same statements are memory no-ops.
    let clone = Capacity::new(4.try_into().unwrap(), 2.try_into().unwrap());
    let mut b = clone.register().unwrap();
    owner(&mut s, &mut b, 100_003, &mut asks);
    let (step, _) = owner(&mut s, &mut b, 120_000, &mut asks);
    assert!(matches!(step, Step::Start(_)), "{step:?}");
    assert_eq!(asks, 1);
}
