//! 032-382: the catch-up a lane's wait for quiet holds in its last 30 s, as
//! TS `quietDemand` (row 011-424), with the moment that count next changes
//! so an owner can state it without polling toward the threshold.
use squeal_scheduler::*;

fn file(lane: u32, path: u32) -> Work {
    Work::new(
        FileId { project: 0, path },
        format!("k{path}"),
        1,
        Lane(lane),
    )
}
fn work(path: u32) -> Work {
    file(0, path)
}
fn step(s: &mut Scheduler, now: u64) -> Step {
    s.step(now, |ask| Some(Grant::local(ask.want)))
}
fn start(s: &mut Scheduler, now: u64) -> Tier {
    let Step::Start(t) = step(s, now) else {
        panic!("expected a tier")
    };
    t
}
fn complete(s: &mut Scheduler, t: &Tier) {
    let files = t.files.iter().map(|&id| (id, Report::Accepted));
    assert!(s.finish(t.id, End::Completed, files));
}
fn caught_up(s: &mut Scheduler, now: u64, lane: u32, paths: std::ops::Range<u32>) {
    for path in paths {
        s.enqueue(now, file(lane, path), Origin::EditCatchUp);
    }
}

#[test]
fn states_the_held_catch_up_only_in_the_last_30_seconds_up_to_64_files() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    caught_up(&mut s, 0, 0, 0..100);
    assert_eq!(s.quiet_demand(0), (0, Some(90_000)));
    assert_eq!(s.quiet_demand(89_999), (0, Some(90_000)));
    // The cached sleep is the wait's end; the demand's own deadline is earlier.
    assert_eq!(step(&mut s, 89_999), Step::Idle(Some(120_000)));
    assert_eq!(s.quiet_demand(90_000), (64, Some(120_000)));
    assert_eq!(s.quiet_demand(119_999), (64, Some(120_000)));
    // The wait ends: the backlog runs and nothing is stated any more.
    assert_eq!(s.quiet_demand(120_000), (0, None));
    let tier = start(&mut s, 120_000);
    assert_eq!(tier.kind, Kind::Backlog);
    assert_eq!(s.quiet_demand(120_000), (0, None));
}

#[test]
fn counts_only_queued_catch_up_of_the_lanes_near_their_end() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    caught_up(&mut s, 0, 0, 0..3);
    caught_up(&mut s, 50_000, 1, 10..15);
    // Backlog of lane 0 is not catch-up.
    s.enqueue(50_000, work(20), Origin::Backlog);
    assert_eq!(s.quiet_demand(95_000), (3, Some(120_000)));
    assert_eq!(s.quiet_demand(140_000), (5, Some(170_000)));
}

#[test]
fn an_edit_that_restarts_the_wait_withdraws_the_demand() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    caught_up(&mut s, 0, 0, 0..4);
    assert_eq!(s.quiet_demand(95_000).0, 4);
    caught_up(&mut s, 95_000, 0, 4..5);
    assert_eq!(s.quiet_demand(95_000), (0, Some(185_000)));
    assert_eq!(s.quiet_demand(185_000), (5, Some(215_000)));
}

#[test]
fn a_release_or_run_all_withdraws_the_demand() {
    for all in [false, true] {
        let mut s = Scheduler::new(Policy::new(1, 10, None));
        caught_up(&mut s, 0, 0, 0..4);
        assert_eq!(s.quiet_demand(100_000).0, 4);
        if all {
            s.release_all();
        } else {
            s.release_catch_up(Some(1));
        }
        assert_eq!(s.quiet_demand(100_000), (0, None));
    }
}

#[test]
fn the_short_wait_after_a_cancel_states_nothing() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    for n in 0..3 {
        s.enqueue(0, work(n), Origin::Backlog);
    }
    let tier = start(&mut s, 0);
    s.enqueue(1, work(9), Origin::Edit);
    assert_eq!(s.step(1, |_| None), Step::Cancel(tier.id, Cancel::Backlog));
    assert!(s.finish(tier.id, End::Cancelled, []));
    let edit = start(&mut s, 2);
    complete(&mut s, &edit);
    assert!(matches!(step(&mut s, 19_999), Step::Idle(Some(20_001))));
    for now in [1, 2, 10_000, 19_999, 20_001] {
        assert_eq!(s.quiet_demand(now), (0, None), "at {now}");
    }
}

#[test]
fn removed_and_running_files_are_not_stated_but_remote_and_dormant_ones_are() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    caught_up(&mut s, 0, 0, 0..6);
    s.forget(work(0).id);
    // A named wait runs one catch-up file before the quiet ends.
    s.promote(1, &[work(1).id], 50_000);
    let batch = start(&mut s, 1);
    assert_eq!(batch.files, [work(1).id]);
    assert_eq!(s.quiet_demand(100_000), (4, Some(120_000)));
    // Stable states queued catch-up under a live wait with no grant: a
    // background route, even a stale one, is not admission (011 C4/C10).
    s.refresh_routes(|w| {
        if w.id == work(2).id {
            (Placement::Remote(None), Placement::Local)
        } else {
            (Placement::Local, Placement::Local)
        }
    });
    assert_eq!(s.quiet_demand(100_000), (4, Some(120_000)));
    complete(&mut s, &batch);
    // A dormant remote keeps its queue and its wait: stable keeps stating it.
    s.remote_dormant(true);
    assert_eq!(s.quiet_demand(100_000), (4, Some(120_000)));
}

#[test]
fn the_step_that_ends_a_wait_ends_its_deadline_at_once() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    caught_up(&mut s, 0, 0, 0..3);
    assert_eq!(s.quiet_demand(10_000), (0, Some(90_000)));
    // A named wait on a source path releases catch-up (024 D1) at 10 s:
    // nothing is left to state and no wake remains at the old 90 s.
    s.release_catch_up(None);
    assert_eq!(s.quiet_demand(10_000), (0, None));
    let tier = start(&mut s, 10_000);
    assert_eq!(tier.files.len(), 3);
    // A later edit moves the deadline to its own lead, not the old one.
    caught_up(&mut s, 20_000, 0, 10..12);
    assert_eq!(s.quiet_demand(20_000), (0, Some(110_000)));
}

#[test]
fn a_slot_lane_never_waits_and_states_nothing() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    s.enqueue(
        0,
        Work {
            slot: Some(4),
            ..work(0)
        },
        Origin::EditCatchUp,
    );
    assert_eq!(s.quiet_demand(100_000), (0, None));
}

/// 032-1414: both waits by lane, each until it ends or somebody asks for everything.
#[test]
fn says_which_lanes_wait_for_quiet_and_until_when() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    let ends = |s: &Scheduler, now| s.quiet_ends(now).collect::<Vec<_>>();
    assert_eq!(ends(&s, 0), vec![]);
    // An edit cuts a run in the background: the rest of it waits for 20 s.
    for path in [1, 2] {
        s.enqueue(0, file(0, path), Origin::Backlog);
    }
    let run = start(&mut s, 0);
    s.enqueue(1_000, file(0, 9), Origin::Edit);
    assert_eq!(step(&mut s, 1_000), Step::Cancel(run.id, Cancel::Backlog));
    assert_eq!(ends(&s, 1_000), vec![(Lane(0), false, 21_000)]);
    caught_up(&mut s, 5_000, 1, 10..12);
    let both = vec![(Lane(0), false, 21_000), (Lane(1), true, 125_000)];
    assert_eq!(ends(&s, 20_999), both);
    assert_eq!(ends(&s, 21_000), both[1..]);
    assert_eq!(ends(&s, 125_000), vec![]);
    s.release_all();
    assert_eq!(ends(&s, 1_000), vec![]);
}

/// 032-1415: an edit reached more files than one run takes, and somebody asks
/// for one of the others. It waits for no quiet; the rest still does.
#[test]
fn a_file_that_somebody_asks_for_does_not_wait_for_quiet() {
    let mut s = Scheduler::new(Policy::new(4, 2, None));
    caught_up(&mut s, 0, 0, 0..4);
    assert_eq!(step(&mut s, 1), Step::Idle(Some(120_000)));
    let id = work(2).id;
    assert!(s.request(id, "k2"));
    let tier = start(&mut s, 1);
    assert_eq!(tier.files, [id]);
    complete(&mut s, &tier);
    assert_eq!(step(&mut s, 2), Step::Idle(Some(120_000)));
}
