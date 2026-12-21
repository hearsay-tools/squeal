//! 032-381: why a lint ask waits, a renewal that never claims, and the
//! narrow withdrawal of the lint demand.
use super::*;
use squeal_scheduler::capacity::AnalysisWait;

/// The refusal of a try that must not grant (`AnalysisPermit` has no Debug).
fn refused<T, E>(r: Result<T, E>) -> E {
    r.err().expect("refused")
}

#[test]
fn pending_then_ready_then_claimed_keeps_one_generation() {
    let (capacity, mut ex) = hosted(2);
    let a = capacity.register().unwrap();
    let root = a.root();
    let lint = a.analysis();
    assert_eq!(refused(lint.try_lint(0)), (2, AnalysisWait::Pending));
    let (_, generation, purpose, ask) = demand(&mut ex, 1);
    assert_eq!(purpose, Purpose::Analysis);
    assert_eq!(
        (ask.want, ask.least, ask.lane, ask.kind),
        (1, 1, host::Lane::Slow, host::Kind::Backlog)
    );
    assert_eq!(lint.offer(50), AnalysisWait::Pending, "no answer yet");
    assert_eq!(ex.staged(60, root, generation, 7, 1), Reply::Installed);
    // Renewals every 100 ms outlive the 250 ms interest without claiming.
    for now in (100..=600).step_by(100) {
        assert_eq!(lint.offer(now), AnalysisWait::Ready);
        assert_eq!(capacity.usage(), Default::default(), "nothing claimed");
    }
    assert_eq!(ex.poll(601), vec![], "no release, no new demand");
    assert_eq!(ex.stats().generations, 1);
    let permit = lint.try_lint(650).unwrap();
    assert_eq!(capacity.usage().local, 1);
    assert_eq!(
        ex.poll(651),
        vec![Notice::Claimed {
            root,
            generation,
            token: 7
        }]
    );
    drop(permit);
    assert_eq!(ex.poll(652), vec![Notice::Release { root, token: 7 }]);
    assert_eq!(capacity.usage(), Default::default());
}

#[test]
fn a_stage_lapses_when_setup_outlasts_the_interest() {
    let (capacity, mut ex) = hosted(2);
    let a = capacity.register().unwrap();
    let root = a.root();
    let lint = a.analysis();
    assert_eq!(lint.offer(0), AnalysisWait::Pending);
    let (_, old, _, _) = demand(&mut ex, 1);
    assert_eq!(ex.staged(2, root, old, 9, 1), Reply::Installed);
    assert_eq!(lint.offer(100), AnalysisWait::Ready);
    // A slow provider setup: no offer for 300 ms. The stage goes with its
    // demand; nothing stays held, and the next try asks again.
    assert_eq!(refused(lint.try_lint(400)), (2, AnalysisWait::Pending));
    let notices = ex.poll(401);
    assert_eq!(notices[0], Notice::Release { root, token: 9 });
    assert!(matches!(notices[1], Notice::Demand { generation, .. } if generation > old));
    assert_eq!(capacity.usage(), Default::default());
}

#[test]
fn busy_renews_its_place_and_failed_allows_progress_without_claiming() {
    let (capacity, mut ex) = hosted(2);
    let a = capacity.register().unwrap();
    let root = a.root();
    let lint = a.analysis();
    assert_eq!(lint.offer(0), AnalysisWait::Pending);
    let (_, generation, _, _) = demand(&mut ex, 1);
    assert_eq!(
        ex.refused(2, root, generation, Answer::Busy),
        Reply::Installed
    );
    for now in (100..=1_000).step_by(100) {
        assert_eq!(lint.offer(now), AnalysisWait::Busy);
    }
    assert_eq!(refused(lint.try_lint(1_050)), (2, AnalysisWait::Busy));
    assert_eq!(ex.stats().generations, 1, "one place kept");
    assert_eq!(ex.poll(1_051), vec![]);
    // An explicit failure on the next generation: clone accounting.
    lint.withdraw();
    assert_eq!(lint.offer(1_100), AnalysisWait::Pending);
    let (_, failed, _, _) = demand(&mut ex, 1_101);
    assert_eq!(
        ex.refused(1_102, root, failed, Answer::Failed),
        Reply::Installed
    );
    assert_eq!(lint.offer(1_150), AnalysisWait::Ready);
    assert_eq!(capacity.usage(), Default::default(), "offer never claims");
    let permit = lint.try_lint(1_200).unwrap();
    assert!(lint.host_failed());
    assert_eq!(capacity.usage().local, 1);
    drop(permit);
    assert_eq!(capacity.usage(), Default::default());
}

#[test]
fn clone_refusals_record_no_demand_and_withdraw_is_narrow() {
    let (capacity, mut ex) = hosted(1);
    let mut a = capacity.register().unwrap();
    let root = a.root();
    let lint = a.analysis();
    let edit = lint.running_edit();
    assert_eq!(refused(lint.try_lint(0)), (1, AnalysisWait::Clone));
    assert_eq!(lint.offer(1), AnalysisWait::Clone);
    assert_eq!(
        ex.poll(2),
        vec![Notice::Running { root, workers: 1 }],
        "an edit runs, no demand"
    );
    drop(edit);
    // The planner's own demand survives the lint withdrawal.
    let mut turn = a.turn(10);
    assert!(turn.offer(ask(Kind::Backlog, 1, 1)).unwrap().wait);
    turn.finish(None);
    assert_eq!(
        lint.offer(11),
        AnalysisWait::Clone,
        "a queued planner first"
    );
    let polled = ex.poll(12);
    let planner = polled
        .iter()
        .find_map(|n| match n {
            Notice::Demand {
                generation,
                purpose: Purpose::Planner,
                ..
            } => Some(*generation),
            _ => None,
        })
        .unwrap();
    lint.withdraw();
    assert_eq!(ex.poll(13), vec![], "nothing of the planner's withdrawn");
    assert_eq!(ex.staged(14, root, planner, 3, 1), Reply::Installed);
}

#[test]
fn withdraw_releases_an_unclaimed_stage_and_ends_a_sent_demand() {
    let (capacity, mut ex) = hosted(2);
    let a = capacity.register().unwrap();
    let root = a.root();
    let lint = a.analysis();
    lint.offer(0);
    let (_, staged, _, _) = demand(&mut ex, 1);
    assert_eq!(ex.staged(2, root, staged, 4, 1), Reply::Installed);
    lint.withdraw();
    assert_eq!(ex.poll(3), vec![Notice::Release { root, token: 4 }]);
    lint.offer(4);
    let (_, sent, _, _) = demand(&mut ex, 5);
    lint.withdraw();
    assert_eq!(
        ex.poll(6),
        vec![Notice::Withdrawn {
            root,
            generation: sent
        }]
    );
    // A claimed permit is not a demand: withdraw leaves it held.
    lint.offer(7);
    let (_, claimed, _, _) = demand(&mut ex, 8);
    assert_eq!(ex.staged(9, root, claimed, 5, 1), Reply::Installed);
    let permit = lint.try_lint(10).unwrap();
    lint.withdraw();
    assert!(matches!(
        ex.poll(11)[..],
        [Notice::Claimed { token: 5, .. }]
    ));
    drop(permit);
    assert_eq!(ex.poll(12), vec![Notice::Release { root, token: 5 }]);
    assert_eq!(capacity.usage(), Default::default());
}

#[test]
fn clone_only_pools_keep_try_backlog_and_answer_ready() {
    let capacity = Capacity::new(1.try_into().unwrap(), 2.try_into().unwrap());
    let a = capacity.register().unwrap();
    let lint = a.analysis();
    assert_eq!(lint.offer(0), AnalysisWait::Ready);
    lint.withdraw();
    let permit = lint.try_lint(1).unwrap();
    assert_eq!(refused(lint.try_lint(2)), (1, AnalysisWait::Clone));
    assert_eq!(refused(lint.try_backlog(3)), 1);
    drop(permit);
    assert!(lint.try_backlog(4).is_ok());
}
