//! 032-381 r1: cancellation against admission. A superseded pass never
//! asks the host or claims; losing clone room ends the demand at once.
use super::*;

#[test]
fn a_superseded_pass_never_claims_an_available_stage() {
    let mut host = Host::new(2);
    let (a, permits) = host.lint();
    let (root, generation) = ask(&a, &mut host);
    let now = host.now();
    assert_eq!(
        host.exchange.staged(now, root, generation, 4, 1),
        Reply::Installed
    );
    // The next input is published while this pass is about to ask.
    permits.invalidate(|| 2);
    let gate = refused(permits.backlog(1));
    assert!(gate.pending, "nothing to record");
    assert_eq!(host.capacity.usage(), Default::default());
    assert_eq!(
        host.poll(),
        vec![Notice::Release { root, token: 4 }],
        "the stage goes back unclaimed and nothing is asked"
    );
}

#[test]
fn a_superseded_pass_never_asks_the_host() {
    let mut host = Host::new(2);
    let (_a, permits) = host.lint();
    permits.invalidate(|| 2);
    let started = Instant::now();
    assert!(refused(permits.backlog(1)).pending);
    assert!(started.elapsed() < PENDING_STEP, "no inline wait");
    assert!(!permits.renewing(1));
    assert!(
        !(host.poll().iter()).any(|n| matches!(n, Notice::Demand { .. })),
        "no fresh demand from a stale pass"
    );
}

#[test]
fn losing_clone_room_withdraws_an_outstanding_demand_at_once() {
    let mut host = Host::new(1);
    let (a, permits) = host.lint();
    let (root, generation) = ask(&a, &mut host);
    let now = host.now();
    assert_eq!(
        host.exchange.refused(now, root, generation, Answer::Busy),
        Reply::Installed
    );
    permits.begin();
    assert!(!refused(permits.backlog(1)).pending, "a real refusal");
    assert!(permits.renewing(1));
    host.poll();
    // Another registration's edit takes the only clone slot.
    let other = host.capacity.register().unwrap();
    let edit = other.analysis().running_edit();
    let gate = refused(permits.backlog(1));
    assert!(
        !gate.pending && gate.limit == 1.0,
        "a clone refusal is real"
    );
    assert!(!permits.renewing(1), "nothing left to renew");
    let notices = host.poll();
    assert!(
        notices.contains(&Notice::Withdrawn { root, generation }),
        "withdrawn before any later tool runs: {notices:?}"
    );
    drop(edit);
}
