//! 032-381: lint permits against the real 365 exchange; the test is the
//! host agent. Real time on one shared origin, with wide margins.
use super::*;
use squeal_scheduler::capacity::{
    Admission, Answer, Capacity, Exchange, Notice, Purpose, Reply, Root, host,
};
use std::{sync::mpsc, thread};

#[path = "permits_cancel.rs"]
mod cancel;

pub(in crate::registration::analysis) struct Host {
    pub(in crate::registration::analysis) capacity: Capacity,
    pub(in crate::registration::analysis) exchange: Exchange,
    pub(in crate::registration::analysis) origin: Instant,
}
impl Host {
    pub(in crate::registration::analysis) fn new(limit: usize) -> Self {
        let (capacity, exchange) =
            Capacity::with_host(limit.try_into().unwrap(), 4.try_into().unwrap());
        Self {
            capacity,
            exchange,
            origin: Instant::now(),
        }
    }
    pub(in crate::registration::analysis) fn now(&self) -> u64 {
        self.origin.elapsed().as_millis() as u64
    }
    pub(in crate::registration::analysis) fn lint(&self) -> (Admission, Permits) {
        let a = self.capacity.register().unwrap();
        let permits = Permits::new(a.analysis(), self.origin);
        // The lane's first input publishes generation 1.
        permits.invalidate(|| 1);
        (a, permits)
    }
    pub(in crate::registration::analysis) fn poll(&mut self) -> Vec<Notice> {
        let now = self.now();
        self.exchange.poll(now)
    }
    /// The one lint demand in this poll.
    pub(in crate::registration::analysis) fn demand(&mut self) -> (Root, u64) {
        let found: Vec<_> = (self.poll().into_iter())
            .filter_map(|n| match n {
                Notice::Demand {
                    root,
                    generation,
                    purpose: Purpose::Analysis,
                    ask,
                } => {
                    assert_eq!(
                        (ask.want, ask.least, ask.lane, ask.kind),
                        (1, 1, host::Lane::Slow, host::Kind::Backlog),
                        "one slow backlog lease"
                    );
                    Some((root, generation))
                }
                _ => None,
            })
            .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        found[0]
    }
}

/// The gate of a backlog try that must not grant.
pub(in crate::registration::analysis) fn refused<T>(r: Result<T, LintGate>) -> LintGate {
    r.err().expect("refused")
}

/// This root's lint demand, asked without a pass (no answer yet).
pub(in crate::registration::analysis) fn ask(a: &Admission, host: &mut Host) -> (Root, u64) {
    assert_eq!(a.analysis().offer(host.now()), AnalysisWait::Pending);
    host.demand()
}

#[test]
fn pending_waits_inline_briefly_then_claims_the_stage() {
    let mut host = Host::new(2);
    let (_a, permits) = host.lint();
    let (tx, rx) = mpsc::channel();
    let agent = thread::spawn(move || {
        assert!(host.exchange.wait(Duration::from_secs(5)));
        let (root, generation) = host.demand();
        let now = host.now();
        assert_eq!(
            host.exchange.staged(now, root, generation, 7, 1),
            Reply::Installed
        );
        tx.send(()).unwrap();
        host
    });
    let permit = permits.backlog(1).unwrap();
    rx.recv().unwrap();
    let mut host = agent.join().unwrap();
    assert!(matches!(
        host.poll()[..],
        [Notice::Claimed { token: 7, .. }]
    ));
    assert!(!permits.renewing(1), "claimed: nothing to renew");
    drop(permit);
    assert!(matches!(
        host.poll()[..],
        [Notice::Release { token: 7, .. }]
    ));
    assert_eq!(host.capacity.usage(), Default::default());
}

#[test]
fn an_unanswered_ask_yields_a_pending_gate_and_supersession_ends_it_at_once() {
    let mut host = Host::new(2);
    let (_a, permits) = host.lint();
    let started = Instant::now();
    let gate = refused(permits.backlog(1));
    let spent = started.elapsed();
    assert!(gate.pending, "never recorded as a refusal");
    assert!(
        spent >= PENDING_STEP * 4 && spent < Duration::from_secs(1),
        "{spent:?}"
    );
    assert!(permits.renewing(1) && !permits.renewing(2));
    let (_, generation) = host.demand();
    // The same pass asks again: the same demand, renewed.
    assert!(refused(permits.backlog(1)).pending);
    assert_eq!(host.poll(), vec![]);
    // Supersession ends it; the old pass leaves without asking or sleeping.
    permits.invalidate(|| 2);
    assert!(!permits.renewing(1));
    let started = Instant::now();
    assert!(refused(permits.backlog(1)).pending);
    assert!(started.elapsed() < PENDING_STEP, "{:?}", started.elapsed());
    let root = _a.root();
    assert_eq!(host.poll(), vec![Notice::Withdrawn { root, generation }]);
}

#[test]
fn busy_renews_one_place_without_claiming_then_a_stage_runs_the_pass() {
    let mut host = Host::new(2);
    let (a, permits) = host.lint();
    let root = a.root();
    let (_, generation) = ask(&a, &mut host);
    let now = host.now();
    assert_eq!(
        host.exchange.refused(now, root, generation, Answer::Busy),
        Reply::Installed
    );
    permits.begin();
    let gate = refused(permits.backlog(1));
    assert!(!gate.pending && gate.limit == 2.0, "a real refusal");
    permits.end(1);
    // Ten idle renewals across a second: one place, no claim, no notice.
    for _ in 0..10 {
        thread::sleep(RENEW);
        assert_eq!(permits.renew(1), Renewal::Again);
    }
    assert_eq!(host.poll(), vec![]);
    assert_eq!(host.exchange.stats().generations, 1);
    let now = host.now();
    assert_eq!(
        host.exchange.staged(now, root, generation, 9, 1),
        Reply::Installed
    );
    assert_eq!(permits.renew(1), Renewal::Run);
    assert_eq!(host.capacity.usage(), Default::default(), "never claims");
    assert_eq!(permits.renew(1), Renewal::Run, "until the pass claims");
    permits.begin();
    let permit = permits.backlog(1).unwrap();
    permits.end(1);
    assert_eq!(permits.renew(1), Renewal::Idle);
    assert!(matches!(
        host.poll()[..],
        [Notice::Claimed { token: 9, .. }]
    ));
    drop(permit);
    assert_eq!(host.poll(), vec![Notice::Release { root, token: 9 }]);
}

#[test]
fn a_stage_lost_to_slow_setup_is_asked_again_and_holds_nothing() {
    let mut host = Host::new(2);
    let (a, permits) = host.lint();
    let root = a.root();
    let (_, old) = ask(&a, &mut host);
    assert!(refused(permits.backlog(1)).pending, "no answer yet");
    let now = host.now();
    assert_eq!(host.exchange.staged(now, root, old, 3, 1), Reply::Installed);
    assert_eq!(permits.renew(1), Renewal::Run);
    // The pass's setup outlasts the interest before its backlog part.
    thread::sleep(Duration::from_millis(300));
    assert!(refused(permits.backlog(1)).pending);
    let notices = host.poll();
    assert_eq!(notices[0], Notice::Release { root, token: 3 });
    assert!(matches!(notices[1], Notice::Demand { generation, .. } if generation > old));
    assert_eq!(host.capacity.usage(), Default::default());
}

#[test]
fn explicit_failure_and_clone_contention_run_on_clone_accounting() {
    let mut host = Host::new(1);
    let (a, permits) = host.lint();
    let root = a.root();
    let (_, generation) = ask(&a, &mut host);
    assert!(refused(permits.backlog(1)).pending, "no answer yet");
    let now = host.now();
    assert_eq!(
        host.exchange.refused(now, root, generation, Answer::Failed),
        Reply::Installed
    );
    // Failed: the idle lane moves on, without claiming.
    assert_eq!(permits.renew(1), Renewal::Run);
    assert_eq!(host.capacity.usage(), Default::default());
    permits.begin();
    let permit = permits.backlog(1).unwrap();
    permits.end(1);
    assert_eq!(host.capacity.usage().local, 1);
    // The clone is full now: a clone refusal, no demand and no renewal.
    permits.invalidate(|| 2);
    permits.begin();
    let gate = refused(permits.backlog(2));
    permits.end(2);
    assert!(!gate.pending && gate.limit == 1.0);
    assert!(!permits.renewing(2));
    assert!(
        !(host.poll().iter()).any(|n| matches!(n, Notice::Demand { .. })),
        "a clone refusal asks the host for nothing"
    );
    drop(permit);
}

#[test]
fn edit_lint_executes_without_a_permit_and_a_pass_without_a_wait_withdraws() {
    let mut host = Host::new(1);
    let (a, permits) = host.lint();
    let root = a.root();
    let edit = permits.edit(1).unwrap();
    assert_eq!(host.poll(), vec![Notice::Running { root, workers: 1 }]);
    assert_eq!(host.capacity.usage().unleased, 1);
    drop(edit);
    assert_eq!(host.poll(), vec![Notice::Running { root, workers: 0 }]);
    // A demand of an earlier pass, then a rerun of the same generation
    // that asks for no backlog part: its end leaves no demand.
    let (_, generation) = ask(&a, &mut host);
    permits.begin();
    let edit = permits.edit(1).unwrap();
    permits.end(1);
    let notices = host.poll();
    assert!(
        notices.contains(&Notice::Withdrawn { root, generation }),
        "{notices:?}"
    );
    // A superseded pass starts no edit part either; the running one keeps
    // its charge until it ends.
    permits.invalidate(|| 2);
    assert!(refused(permits.edit(1)).pending);
    assert_eq!(host.capacity.usage().unleased, 1);
    drop(edit);
    assert_eq!(host.capacity.usage(), Default::default());
}

#[test]
fn renewals_never_pass_a_queued_engine_waiter_and_resume_after_it() {
    let mut host = Host::new(1);
    let (a, permits) = host.lint();
    let mut engine = host.capacity.register().unwrap();
    let (_, lint) = ask(&a, &mut host);
    assert!(refused(permits.backlog(1)).pending, "no answer yet");
    let now = host.now();
    assert_eq!(
        host.exchange.refused(now, a.root(), lint, Answer::Busy),
        Reply::Installed
    );
    assert_eq!(permits.renew(1), Renewal::Run, "pending to busy");
    permits.begin();
    assert!(!refused(permits.backlog(1)).pending);
    permits.end(1);
    assert_eq!(permits.renew(1), Renewal::Again);
    // An engine owner queues on the clone: lint yields (TS `take` refuses
    // with live waiters), drops renewal and falls back to its 2 s recheck.
    let ask = squeal_scheduler::Ask {
        lane: squeal_scheduler::Lane(0),
        kind: squeal_scheduler::Kind::Backlog,
        want: 1,
        least: 1,
        pool: squeal_scheduler::PoolAsk::of(squeal_scheduler::Kind::Backlog),
    };
    let mut turn = engine.turn(host.now());
    assert!(turn.offer(ask).unwrap().wait);
    turn.finish(None);
    assert_eq!(permits.renew(1), Renewal::Run);
    assert!(!permits.renewing(1));
    permits.begin();
    let gate = refused(permits.backlog(1));
    permits.end(1);
    assert!(!gate.pending, "a clone refusal is a real wait");
    let notices = host.poll();
    let planner = (notices.iter())
        .find_map(|n| match n {
            Notice::Demand {
                generation,
                purpose: Purpose::Planner,
                ..
            } => Some(*generation),
            _ => None,
        })
        .unwrap();
    assert!(
        notices.contains(&Notice::Withdrawn {
            root: a.root(),
            generation: lint
        }),
        "{notices:?}"
    );
    let now = host.now();
    assert_eq!(
        host.exchange.staged(now, engine.root(), planner, 5, 1),
        Reply::Installed
    );
    let mut turn = engine.turn(host.now());
    assert!(!turn.offer(ask).unwrap().wait, "the engine is served first");
    turn.finish(None);
    drop(engine);
    // With no waiter left, lint's next recheck asks the host again.
    host.poll();
    assert!(refused(permits.backlog(1)).pending, "no answer yet");
    let (_, again) = host.demand();
    assert!(again > planner);
}
