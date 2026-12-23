//! Same-root and sibling contention, overlapping incarnations of one id,
//! a configuration conflict, and claims across retirement.

use squeal_daemon::host_pool::agent::Standing;

use crate::common::{Runtime, busy_elsewhere};
use crate::rig::*;

#[test]
fn a_release_of_the_same_root_lets_its_other_purpose_look_in_the_same_round() {
    let rt = Runtime::new("ag-sameroot");
    let mut rig = Rig::new(4);
    let mut a = rig.admit();
    rig.register(&a, &rt, config("a", 2));
    offer(&mut a, rig.now(), backlog(2));
    rig.round();
    launch(&mut a, rig.now(), backlog(2), 2).unwrap();
    rig.round();
    // The root's analysis waits for a permit: the planner holds both.
    let lint = a.analysis();
    assert!(lint.try_backlog(rig.now()).is_err());
    rig.round();
    assert_eq!(rig.agent.counts().busy, 1);
    // The planner's tier is acknowledged: the release and the analysis's
    // look happen in one round, without waiting for the 2 s recheck.
    ack(&mut a, rig.now());
    let before = rig.agent.counts();
    rig.round();
    let after = rig.agent.counts();
    assert_eq!(
        (
            after.rechecks - before.rechecks,
            after.staged - before.staged
        ),
        (1, 1)
    );
    let permit = lint
        .try_backlog(rig.now())
        .expect("staged for the analysis");
    rig.round();
    assert_eq!(busy_elsewhere(&rt, &[0, 1]), vec![0]);
    drop(permit);
    rig.round();
    assert!(busy_elsewhere(&rt, &[0, 1]).is_empty());
}

#[test]
fn a_sibling_root_in_the_same_directory_looks_when_the_other_releases() {
    let rt = Runtime::new("ag-sibling");
    let mut rig = Rig::new(4);
    let (mut a, mut b) = (rig.admit(), rig.admit());
    rig.register(&a, &rt, config("wa", 2));
    rig.register(&b, &rt, config("wb", 2));
    offer(&mut a, rig.now(), backlog(2));
    rig.round();
    launch(&mut a, rig.now(), backlog(2), 2).unwrap();
    rig.round();
    assert!(offer(&mut b, rig.now(), backlog(2)).is_some_and(|g| g.wait));
    rig.round();
    assert_eq!(rig.agent.counts().busy, 1, "the sibling's permits are held");
    assert!(mark(&rt, "wb").is_some(), "the sibling states its wait");
    ack(&mut a, rig.now());
    rig.round();
    assert_eq!(rig.agent.counts().staged, 2, "the sibling looked at once");
    launch(&mut b, rig.now(), backlog(2), 2).unwrap();
    rig.round();
    assert!(mark(&rt, "wa").is_none());
    assert_eq!(mark(&rt, "wb").unwrap().1, 2);
}

#[test]
fn incarnations_of_one_id_share_a_pool_and_retiring_one_keeps_the_survivors_permits() {
    let rt = Runtime::new("ag-sameid");
    let mut rig = Rig::new(8);
    let mut old = rig.admit();
    rig.register(&old, &rt, config("w", 3));
    offer(&mut old, rig.now(), backlog(2));
    rig.round();
    launch(&mut old, rig.now(), backlog(2), 2).unwrap();
    rig.round();
    // The replacement registers while the old incarnation still runs.
    let mut new = rig.admit();
    assert_eq!(rig.register(&new, &rt, config("w", 3)), Standing::Served);
    offer(&mut new, rig.now(), backlog(1));
    rig.round();
    launch(&mut new, rig.now(), backlog(1), 1).unwrap();
    rig.round();
    assert_eq!(mark(&rt, "w").unwrap().1, 3, "one mark states both");
    assert_eq!(rig.agent.weights().len(), 1, "one pool, one weight");
    assert_eq!(rig.agent.weights()[0].workers, 3);
    assert_eq!(busy_elsewhere(&rt, &[0, 1, 2]), vec![0, 1, 2]);
    // The old one drops with its claim held: its permits close, the
    // survivor's stay, and the mark states the survivor alone.
    drop(old);
    rig.round();
    assert_eq!(busy_elsewhere(&rt, &[0, 1, 2]), vec![2]);
    assert_eq!(mark(&rt, "w").unwrap().1, 1);
    assert_eq!(rig.agent.weights()[0].workers, 1);
    ack(&mut new, rig.now());
    rig.round();
    assert!(mark(&rt, "w").is_none());
    assert!(busy_elsewhere(&rt, &[0, 1, 2]).is_empty());
}

#[test]
fn a_conflicting_registration_stays_pending_and_serves_after_the_live_one_retires() {
    let rt = Runtime::new("ag-conflict");
    let mut rig = Rig::new(8);
    let mut live = rig.admit();
    rig.register(&live, &rt, config("w", 2));
    offer(&mut live, rig.now(), backlog(2));
    rig.round();
    launch(&mut live, rig.now(), backlog(2), 2).unwrap();
    rig.round();
    let mut other = rig.admit();
    assert_eq!(
        rig.register(&other, &rt, config("w", 3)),
        Standing::Conflict
    );
    // Its demand is neither refused nor failed: it stays pending, for 4 s.
    rig.hold(4_000, |now| {
        let grant = offer(&mut other, now, backlog(1)).unwrap();
        assert!(grant.wait && grant.workers == 0, "{grant:?}");
    });
    let (c, stats) = (rig.agent.counts(), rig.agent.stats());
    assert_eq!((c.busy, c.failed, stats.failures), (0, 0, 0));
    assert_eq!(rig.agent.standing(other.root()), Some(Standing::Conflict));
    assert!(c.registrations >= 3, "retried every 2 s: {c:?}");
    // The live one retires: the waiting one registers in the same round
    // and its pending demand looks.
    drop(live);
    rig.round();
    assert_eq!(rig.agent.standing(other.root()), Some(Standing::Served));
    assert_eq!(rig.agent.counts().staged, 2);
    // A conflicting root dropped while waiting leaves nothing behind.
    let late = rig.admit();
    assert_eq!(rig.register(&late, &rt, config("w", 1)), Standing::Conflict);
    drop(late);
    rig.round();
    assert_eq!(rig.agent.tracked(), 2, "the served root and its stage");
}
