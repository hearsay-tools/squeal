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

/// As the engine queues an edit that reaches every file of a slot runner.
fn slots(s: &mut Scheduler, files: u32, revision: u64) {
    for path in 0..files {
        let mut w = work(path, revision);
        (w.many, w.slot) = (path >= 4, Some(5));
        s.enqueue(0, w, Origin::Edit);
    }
}

#[test]
fn a_runner_with_slots_opens_several_of_them() {
    let mut s = scheduler();
    slots(&mut s, 60, 1);
    // The first ones need no permit, and the others do not wait for their end.
    let first = start(&mut s, 0, 1);
    assert_eq!((first.kind, first.files.len()), (Kind::Edit, 4));
    let mut open = vec![];
    for _ in 0..4 {
        let tier = start(&mut s, 0, 1);
        assert_eq!((tier.kind, tier.files.len()), (Kind::Backlog, 5));
        assert_eq!(tier.allocation, Allocation::Local(1));
        assert_eq!(tier.pool, PoolAsk::of(Kind::Backlog));
        assert_eq!(s.origin(tier.files[0]), Origin::Edit);
        open.push(tier);
    }
    // No more than the background has, whatever the pool says.
    assert!(matches!(
        s.step(0, |_| Some(Grant::local(1))),
        Step::Idle(_)
    ));
    // The next edit waits for none of them.
    complete(&mut s, &first);
    let mut other = work(900, 2);
    (other.priority, other.slot) = (Priority::Edited, Some(5));
    s.enqueue(1, other, Origin::Edit);
    let next = start(&mut s, 1, 0);
    assert_eq!((next.kind, next.files[0].path), (Kind::Edit, 900));
    complete(&mut s, &next);
    complete(&mut s, &open.pop().unwrap());
    assert_eq!(start(&mut s, 2, 1).files.len(), 5);
}

#[test]
fn what_an_edit_changed_starts_before_the_rest_of_the_edit_before() {
    let mut s = scheduler();
    slots(&mut s, 60, 1);
    let first = start(&mut s, 0, 1);
    let mut other = work(900, 2);
    (other.priority, other.slot) = (Priority::Edited, Some(5));
    s.enqueue(1, other, Origin::Edit);
    // It waits for the run of the edit before. No other may take its place.
    assert!(matches!(
        s.step(1, |_| Some(Grant::local(1))),
        Step::Idle(_)
    ));
    complete(&mut s, &first);
    assert_eq!(start(&mut s, 2, 1).files[0].path, 900);
}

#[test]
fn without_a_permit_a_runner_with_slots_has_one_run_at_a_time() {
    let mut s = scheduler();
    slots(&mut s, 30, 1);
    for run in 0..3 {
        let tier = start(&mut s, run, 0);
        assert_eq!((tier.kind, tier.files.len()), (Kind::Edit, 4), "{run}");
        assert!(matches!(s.step(run, |_| None), Step::Idle(_)), "{run}");
        complete(&mut s, &tier);
    }
    // Nor one without a permit beside those that have one.
    let open = start(&mut s, 3, 1);
    assert_eq!(open.kind, Kind::Backlog);
    assert!(matches!(s.step(3, |_| None), Step::Idle(Some(_))));
    complete(&mut s, &open);
    assert_eq!(start(&mut s, 4, 0).kind, Kind::Edit);
}

/// As for every run of such a runner: its host ends it, and what the disk says
/// then decides whether the result counts.
#[test]
fn the_next_edit_of_all_cuts_no_run_of_a_runner_with_slots() {
    let mut s = scheduler();
    slots(&mut s, 60, 1);
    let open: Vec<_> = (0..4).map(|_| start(&mut s, 0, 1)).collect();
    let taken: Vec<_> = open.iter().flat_map(|t| t.files.clone()).collect();
    slots(&mut s, 60, 2);
    // Nor does a file run twice at once, or another run take more places.
    let mut more = vec![];
    loop {
        match s.step(1, |_| Some(Grant::local(1))) {
            Step::Start(tier) => more.push(tier),
            Step::Idle(_) => break,
            Step::Cancel(..) => panic!("cut"),
        }
    }
    assert!(more.len() <= 1, "{more:?}");
    let files = more.iter().flat_map(|t| &t.files);
    assert!(files.clone().all(|id| !taken.contains(id)), "{more:?}");
}

#[test]
fn two_worktrees_with_broad_edits_share_few_permits() {
    let mut trees = [scheduler(), scheduler()];
    let mut open: [Vec<Tier>; 2] = Default::default();
    let mut ran = [0, 0];
    for s in &mut trees {
        slots(s, 60, 1);
    }
    for now in 0..200 {
        for (n, s) in trees.iter_mut().enumerate() {
            let held = |open: &[Vec<Tier>; 2]| {
                let all = open.iter().flatten();
                all.filter(|t| t.allocation != Allocation::Unleased).count()
            };
            while let Step::Start(tier) = {
                let free = 2 - held(&open);
                s.step(now, |_| (free > 0).then(|| Grant::local(1)))
            } {
                open[n].push(tier);
            }
            // The pool has two, and each worktree at most one run without.
            assert!(held(&open) <= 2);
            let more = open[n].iter().filter(|t| t.kind == Kind::Edit);
            assert!(more.count() <= 1);
            // Neither of them waits for the end of the other's edit.
            assert!(!open[n].is_empty() || s.queued().next().is_none());
        }
        for (n, s) in trees.iter_mut().enumerate() {
            if !open[n].is_empty() {
                let tier = open[n].remove(0);
                complete(s, &tier);
                ran[n] += tier.files.len();
            }
        }
    }
    assert_eq!(ran, [60, 60]);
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

/// No permit is free, and one of the runs that have one is the edit's.
#[test]
fn while_a_run_of_an_edits_slots_goes_on_no_background_file_is_an_edits() {
    for slot in [Some(1), Some(5), None] {
        for (origin, as_what) in BACKGROUND {
            let mut s = scheduler();
            slots(&mut s, 60, 1);
            let first = start(&mut s, 0, 1);
            let open = start(&mut s, 0, 1);
            complete(&mut s, &first);
            let mut other = work(900, 1);
            (other.lane, other.slot) = (Lane(1), slot);
            as_what(&mut other);
            s.enqueue(0, other, origin);
            for grant in [unanswered as fn(Ask) -> Option<Grant>, |_| None] {
                let step = s.step(1, grant);
                assert!(matches!(step, Step::Idle(Some(_))), "{slot:?}: {step:?}");
            }
            complete(&mut s, &open);
            let mut ran = vec![];
            let mut now = 1;
            while ran.len() < 52 {
                match s.step(now, |_| Some(Grant::local(1))) {
                    Step::Start(tier) => {
                        complete(&mut s, &tier);
                        ran.extend(tier.files.iter().map(|id| id.path));
                    }
                    Step::Idle(Some(wake)) if wake > now => now = wake,
                    other => panic!("{slot:?}: {} ran, then {other:?}", ran.len()),
                }
            }
            ran.sort_unstable();
            assert!(ran.into_iter().eq((9..60).chain([900])), "{slot:?}");
        }
    }
}

/// 032-1034 with part four: the runs of a broad edit that have ended and are
/// not saved count for the same limit as those of the background.
#[test]
fn a_broad_edit_waits_for_its_saves_as_the_background_does() {
    let mut s = scheduler();
    slots(&mut s, 2_000, 1);
    let first = start(&mut s, 0, 1);
    complete(&mut s, &first);
    let mut unsaved = vec![];
    while let Step::Start(tier) = s.step(1, |_| Some(Grant::local(1))) {
        assert_eq!(tier.kind, Kind::Backlog);
        assert!(s.answered(tier.id));
        unsaved.push(tier);
    }
    assert_eq!(unsaved.len(), s.unsaved_limit());
    assert!(!s.slots_go_on(1) && !s.edit_is_due(1) && s.is_edit(unsaved[0].id));
    // What the next edit changed waits for none of them.
    let mut other = work(9_000, 2);
    (other.priority, other.slot) = (Priority::Edited, Some(5));
    s.enqueue(2, other, Origin::Edit);
    assert!(s.edit_is_due(2));
    let next = start(&mut s, 2, 0);
    assert_eq!((next.kind, next.files[0].path), (Kind::Edit, 9_000));
    complete(&mut s, &next);
    complete(&mut s, &unsaved.pop().unwrap());
    assert_eq!(start(&mut s, 3, 1).kind, Kind::Backlog);
}
