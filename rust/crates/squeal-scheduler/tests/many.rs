//! 032-907. An edit that very many tests import directly, none of which has
//! its name. All are the edit's work, but not in hundreds of runs of four.
use squeal_scheduler::*;

const EACH_MS: u64 = 20;

fn work(path: u32, revision: u64) -> Work {
    let id = FileId { project: 0, path };
    let mut w = Work::new(id, format!("k{path}-{revision}"), revision, Lane(0));
    w.duration_ms = Some(EACH_MS);
    w.priority = Priority::Direct;
    w
}
/// As the engine queues one edit: the first four, then the rest as one of many.
fn edit(s: &mut Scheduler, now: u64, files: u32, revision: u64) {
    for path in 0..files {
        let mut w = work(path, revision);
        w.many = path >= 4;
        s.enqueue(now, w, Origin::Edit);
    }
}
fn scheduler() -> Scheduler {
    Scheduler::new(Policy::new(4, 200, None))
}
fn start(s: &mut Scheduler, now: u64, workers: usize) -> Tier {
    let offer = |ask: Ask| Some(Grant::local(workers.min(ask.want)));
    match s.step(now, offer) {
        Step::Start(tier) => tier,
        other => panic!("expected a tier, got {other:?}"),
    }
}
fn complete(s: &mut Scheduler, t: &Tier) {
    let files = t.files.iter().map(|&id| (id, Report::Accepted));
    assert!(s.finish(t.id, End::Completed, files));
}

#[test]
fn a_thousand_importers_take_a_few_runs_and_none_of_them_waits() {
    let mut s = scheduler();
    edit(&mut s, 0, 1_000, 1);
    let first = start(&mut s, 0, 8);
    assert_eq!((first.kind, first.files.len()), (Kind::Edit, 4));
    complete(&mut s, &first);
    let mut runs = vec![4];
    while s.queued().next().is_some() {
        // Somebody who waits for the edit waits for every one of them.
        let id = s.queued().next().unwrap().id;
        assert_eq!(s.origin(id), Origin::Edit);
        let tier = start(&mut s, 0, 8);
        // No wider than the background, and under its ceiling.
        assert_eq!(tier.allocation, Allocation::Local(8));
        assert_eq!(tier.pool, PoolAsk::of(Kind::Backlog));
        complete(&mut s, &tier);
        runs.push(tier.files.len());
    }
    // An early failure is told no later than from runs of four.
    assert_eq!(runs, [4, 8, 16, 32, 64, 128, 200, 200, 200, 148]);
}

#[test]
fn slow_ones_share_a_run_for_about_a_second() {
    let mut s = scheduler();
    for path in 0..100 {
        let mut w = work(path, 1);
        w.many = true;
        w.duration_ms = Some(if path < 50 { 100 } else { 3_000 });
        s.enqueue(0, w, Origin::Edit);
    }
    for files in [8, 16, 26] {
        let quick = start(&mut s, 0, 8);
        assert!(quick.estimated_end <= 1_000.0, "{}", quick.estimated_end);
        assert_eq!(quick.files.len(), files);
        complete(&mut s, &quick);
    }
    // Each one is longer than that: one round of the workers.
    assert_eq!(start(&mut s, 0, 8).files.len(), 8);
}

#[test]
fn without_room_they_run_as_today() {
    for workers in [0, 1, 2] {
        let mut s = scheduler();
        for path in 0..40 {
            let mut w = work(path, 1);
            (w.many, w.duration_ms) = (true, Some(900));
            s.enqueue(0, w, Origin::Edit);
        }
        let Step::Start(tier) = s.step(0, |_| (workers > 0).then(|| Grant::local(workers))) else {
            panic!("an edit's work waits for no permit")
        };
        assert_eq!((tier.kind, tier.files.len()), (Kind::Edit, 4), "{workers}");
        assert_eq!(tier.allocation, Allocation::Unleased);
    }
}

#[test]
fn the_next_edit_cuts_their_run_and_they_follow_it_at_once() {
    let mut s = scheduler();
    edit(&mut s, 0, 300, 1);
    let first = start(&mut s, 0, 8);
    complete(&mut s, &first);
    let many = start(&mut s, 0, 8);
    assert_eq!((many.kind, many.files.len()), (Kind::Backlog, 8));
    // Its own rest does not cut it.
    assert!(!matches!(s.step(1, |_| None), Step::Cancel(..)));
    let mut other = work(900, 2);
    other.priority = Priority::Edited;
    s.enqueue(2, other, Origin::Edit);
    assert_eq!(s.step(2, |_| None), Step::Cancel(many.id, Cancel::Backlog));
    assert!(s.finish(many.id, End::Cancelled, []));
    let next = start(&mut s, 3, 8);
    assert_eq!(next.files[0].path, 900);
    complete(&mut s, &next);
    // No 20 s of quiet: they are still the work of an edit.
    assert_eq!(start(&mut s, 4, 8).files.len(), 8);
}

#[test]
fn an_answer_that_is_on_its_way_is_awaited() {
    let mut s = scheduler();
    edit(&mut s, 0, 300, 1);
    let first = start(&mut s, 0, 8);
    complete(&mut s, &first);
    let asked = |ask: Ask| {
        let mut grant = Grant::local(ask.want);
        grant.wait = true;
        Some(grant)
    };
    // A run of four now would ask anew after it, and so on to the last file.
    assert!(matches!(s.step(1, asked), Step::Idle(Some(_))));
    assert_eq!(start(&mut s, 2, 8).files.len(), 8);
}

#[test]
fn a_file_that_went_first_for_the_edit_before_still_does() {
    let mut s = scheduler();
    s.enqueue(0, work(500, 1), Origin::Edit);
    // Before it could run, an edit reaches it among very many others.
    for path in 0..=500 {
        let mut w = work(path, 2);
        w.many = path >= 3;
        s.enqueue(1, w, Origin::Edit);
    }
    let first = start(&mut s, 2, 8);
    assert!(first.files.iter().any(|id| id.path == 500), "{first:?}");
}

/// Files that no run has timed yet, and how long each run of them takes.
fn untimed(
    s: &mut Scheduler,
    files: u32,
    revision: u64,
    took: impl Fn(usize) -> u64,
) -> Vec<usize> {
    for path in 0..files {
        let mut w = work(path, revision);
        (w.many, w.duration_ms) = (true, None);
        s.enqueue(0, w, Origin::Edit);
    }
    let mut runs = vec![];
    while s.queued().next().is_some() {
        let tier = start(s, 0, 8);
        s.took(tier.id, took(runs.len()));
        complete(s, &tier);
        runs.push(tier.files.len());
    }
    runs
}

#[test]
fn files_without_a_known_time_count_as_the_slowest_of_the_runs_before() {
    let mut s = scheduler();
    // Before the first four have ended, any of them may be slow.
    assert_eq!(untimed(&mut s, 100, 1, |_| EACH_MS), [4, 8, 16, 32, 40]);
    // The next edit knows nothing of its files again.
    assert_eq!(untimed(&mut s, 30, 2, |_| 300), [4, 8, 16, 2]);
    // One slow file, and the others would wait for the next one like it.
    let slow = |run| if run == 1 { 4_500 } else { EACH_MS };
    assert_eq!(untimed(&mut s, 32, 3, slow), [4, 8, 4, 4, 4, 4, 4]);
}

#[test]
fn what_another_lane_shows_says_nothing_of_them() {
    let mut s = scheduler();
    let mut other = work(900, 1);
    (other.lane, other.priority) = (Lane(1), Priority::Edited);
    s.enqueue(0, other, Origin::Edit);
    for path in 0..40 {
        let mut w = work(path, 1);
        (w.many, w.duration_ms) = (true, None);
        s.enqueue(0, w, Origin::Edit);
    }
    let quick = start(&mut s, 0, 8);
    assert_eq!(quick.lane, Lane(1));
    s.took(quick.id, EACH_MS);
    complete(&mut s, &quick);
    assert_eq!(start(&mut s, 0, 8).files.len(), 4);
}

/// Lane 0 has the rest of a broad edit, and lane 1 one file of another runner.
fn beside(slot: Option<usize>, origin: Origin, as_what: AsWhat) -> Scheduler {
    let mut s = scheduler();
    edit(&mut s, 0, 300, 1);
    let first = start(&mut s, 0, 8);
    complete(&mut s, &first);
    let mut other = work(900, 1);
    (other.lane, other.slot) = (Lane(1), slot);
    as_what(&mut other);
    s.enqueue(0, other, origin);
    s
}
fn unanswered(_: Ask) -> Option<Grant> {
    let mut grant = Grant::local(0);
    grant.wait = true;
    Some(grant)
}
type AsWhat = fn(&mut Work);
const BACKGROUND: [(Origin, AsWhat); 3] = [
    (Origin::Backlog, |_| {}),
    (Origin::Backlog, |w| (w.forced, w.second) = (true, true)),
    (Origin::CatchUp, |_| {}),
];

/// 032-982: the engine ended here, on a run without a file.
#[test]
fn while_the_rest_of_an_edit_awaits_its_permit_no_background_file_is_an_edits() {
    for slot in [Some(1), Some(5), None] {
        for (origin, as_what) in BACKGROUND {
            let mut s = beside(slot, origin, as_what);
            let step = s.step(1, unanswered);
            assert!(matches!(step, Step::Idle(Some(_))), "{slot:?}: {step:?}");
            // With the answer every one of them runs, the edit's first.
            let mut ran = vec![];
            let mut now = 1;
            while ran.len() < 297 {
                match s.step(now, |ask| Some(Grant::local(ask.want.min(8)))) {
                    Step::Start(tier) => {
                        complete(&mut s, &tier);
                        ran.extend(tier.files.iter().map(|id| id.path));
                    }
                    Step::Idle(Some(wake)) if wake > now => now = wake,
                    other => panic!("{slot:?}: {} ran, then {other:?}", ran.len()),
                }
            }
            assert_ne!(ran[0], 900, "{slot:?}");
            ran.sort_unstable();
            assert!(ran.into_iter().eq((4..300).chain([900])), "{slot:?}");
        }
    }
}

#[test]
fn an_older_edit_of_another_runner_awaits_no_permit_of_this_one() {
    for slot in [Some(1), Some(5), None] {
        let mut s = beside(slot, Origin::Edit, |w| w.older = true);
        let mut look = work(901, 1);
        (look.lane, look.slot) = (Lane(1), slot);
        (look.forced, look.second) = (true, true);
        s.enqueue(0, look, Origin::Backlog);
        let Step::Start(tier) = s.step(1, unanswered) else {
            panic!("{slot:?}")
        };
        assert_eq!((tier.kind, tier.files[0].path), (Kind::Edit, 900));
        assert_eq!(tier.files.len(), 1, "{slot:?}");
    }
}
