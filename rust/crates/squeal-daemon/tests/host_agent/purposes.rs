//! Planner, return and analysis demands of one incarnation share one mark,
//! while the driver keeps one waiting generation per incarnation: the
//! agent withdraws it only when no purpose of the root is still refused.

use squeal_scheduler::capacity::{Back, Entitlement};
use squeal_scheduler::{Allocation, Kind};

use crate::common::{Runtime, busy_elsewhere, hold_elsewhere};
use crate::rig::*;

#[test]
fn three_purposes_share_one_mark_and_cancelling_the_latest_wait_keeps_the_survivors() {
    let rt = Runtime::new("ag-three");
    let mut rig = Rig::new(4);
    let holder = hold_elsewhere(&rt, &[0, 1]);
    let mut a = rig.admit();
    rig.register(&a, &rt, config("a", 2));
    // Analysis asks only while no engine waits in the clone queue: first.
    let lint = a.analysis();
    assert!(lint.try_backlog(rig.now()).is_err());
    rig.round();
    let (want, grant, since) = mark(&rt, "a").unwrap();
    assert_eq!((want, grant), (1, 0));
    // Time passes, so a lost wait would restart its age.
    rig.hold(100, |now| assert!(lint.try_backlog(now).is_err()));
    offer(&mut a, rig.now(), backlog(2));
    rig.round();
    assert_eq!(mark(&rt, "a").unwrap(), (2, 0, since));
    let w = work(0);
    let remote = tier(Kind::Backlog, Allocation::Remote(None), 1);
    let permit = a.handoff().flight(Entitlement::of(&remote, &[&w]));
    assert_eq!(permit.back(), Back::Busy);
    rig.round();
    let c = rig.agent.counts();
    assert_eq!((c.looks, c.busy), (3, 3), "{c:?}");
    // One mark: the latest refused look's want, the first wait's age.
    assert_eq!(mark(&rt, "a").unwrap(), (1, 0, since));
    // The latest wait (the return) is cancelled while two others wait: the
    // driver keeps the wait and both survivors restate their want at once.
    permit.cancel();
    rig.round();
    assert_eq!(rig.agent.counts().rechecks, 2);
    assert_eq!(mark(&rt, "a").unwrap(), (2, 0, since), "seniority kept");
    // The analysis interest lapses (it does not renew behind a waiting
    // engine); the planner keeps renewing and keeps the age.
    rig.hold(300, |now| {
        offer(&mut a, now, backlog(2));
    });
    assert_eq!(mark(&rt, "a").unwrap(), (2, 0, since));
    assert_eq!(rig.agent.counts().rechecks, 3, "restated after the lapse");
    // The last wait lapses: the driver's wait and the mark go now, not
    // after TS's 30 s forget.
    rig.hold(300, |_| ());
    assert!(mark(&rt, "a").is_none());
    assert_eq!(rig.agent.tracked(), 1, "only the root");
    drop(lint);
    holder.kill();
}

#[test]
fn the_planners_wait_withdraws_while_the_returns_survives_and_is_staged_later() {
    let rt = Runtime::new("ag-survive");
    let mut rig = Rig::new(4);
    let first = hold_elsewhere(&rt, &[0]);
    let second = hold_elsewhere(&rt, &[1]);
    let mut a = rig.admit();
    rig.register(&a, &rt, config("a", 2));
    offer(&mut a, rig.now(), backlog(2));
    rig.round();
    let since = mark(&rt, "a").unwrap().2;
    // Time passes, so a lost wait would restart its age.
    rig.hold(100, |now| {
        offer(&mut a, now, backlog(2));
    });
    // A routed dispatch returns behind the refused planner: refused too,
    // and the driver's waiting generation.
    let w = work(0);
    let remote = tier(Kind::Backlog, Allocation::Remote(None), 1);
    let permit = a.handoff().flight(Entitlement::of(&remote, &[&w]));
    assert_eq!(permit.back(), Back::Busy);
    rig.round();
    assert_eq!(rig.agent.counts().busy, 2);
    // The planner's next turn observes the routed tier as active: its own
    // wait is withdrawn first. The driver keeps the wait (the return's),
    // and the return restates its want at once.
    let mut turn = a.turn(rig.now());
    assert!(turn.offer(backlog(2)).is_none_or(|g| g.workers == 0));
    turn.finish(Some(&remote));
    rig.round();
    let c = rig.agent.counts();
    assert_eq!((c.busy, c.rechecks), (3, 1), "{c:?}");
    assert_eq!(
        mark(&rt, "a").unwrap(),
        (1, 0, since),
        "the return's want, the first age"
    );
    // One permit frees elsewhere; the return's recheck stages it.
    first.kill();
    let mut leased = false;
    rig.hold(2_100, |_| match permit.back() {
        Back::Leased(1) => leased = true,
        Back::Busy => assert!(!leased),
        other => panic!("{other:?}"),
    });
    assert!(leased);
    // Fully served: the mark states the grant and no wait age.
    assert_eq!(mark(&rt, "a").unwrap(), (1, 1, -1));
    assert_eq!(busy_elsewhere(&rt, &[0]), vec![0]);
    // The return is cancelled before it ran: its lease goes, nothing waits.
    permit.cancel();
    rig.round();
    assert!(mark(&rt, "a").is_none());
    assert!(busy_elsewhere(&rt, &[0]).is_empty());
    second.kill();
}

#[test]
fn a_stale_reply_for_the_latest_wait_leaves_the_other_purpose_waiting() {
    let rt = Runtime::new("ag-stale3");
    let mut rig = Rig::new(4);
    let holder = hold_elsewhere(&rt, &[0, 1]);
    let mut a = rig.admit();
    rig.register(&a, &rt, config("a", 2));
    offer(&mut a, rig.now(), backlog(2));
    rig.round();
    let since = mark(&rt, "a").unwrap().2;
    // Time passes, so a lost wait would restart its age.
    rig.hold(100, |now| {
        offer(&mut a, now, backlog(2));
    });
    let w = work(0);
    let remote = tier(Kind::Backlog, Allocation::Remote(None), 1);
    let permit = a.handoff().flight(Entitlement::of(&remote, &[&w]));
    assert_eq!(permit.back(), Back::Busy);
    // The return is cancelled during its own refused look.
    rig.during_io(10, move || permit.cancel());
    rig.round();
    let c = rig.agent.counts();
    assert_eq!((c.busy, c.stale_refusals), (2, 1), "{c:?}");
    // TS's one pending want: the stale look's want shows until the planner
    // restates its own, at once; the age stays the planner's.
    assert_eq!(mark(&rt, "a").unwrap(), (1, 0, since));
    rig.round();
    assert_eq!(mark(&rt, "a").unwrap(), (2, 0, since));
    // The planner's wait is still the driver's: its lapse clears the mark.
    rig.hold(300, |_| ());
    assert!(mark(&rt, "a").is_none());
    holder.kill();
}
