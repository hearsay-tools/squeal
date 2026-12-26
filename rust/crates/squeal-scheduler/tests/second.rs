//! 032-904: a run that only looks again at a new failure.
use squeal_scheduler::*;

fn work(path: u32) -> Work {
    Work::new(FileId { project: 0, path }, format!("k{path}"), 1, Lane(0))
}
fn look(path: u32) -> Work {
    let mut w = work(path);
    (w.forced, w.second) = (true, true);
    w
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
/// File 0 has run and is looked at again.
fn owed() -> Scheduler {
    let mut s = Scheduler::new(Policy::new(2, 10, None));
    s.enqueue(0, work(0), Origin::Edit);
    let t = start(&mut s, 0);
    assert!(s.finish(t.id, End::Completed, [(work(0).id, Report::Accepted)]));
    assert!(!s.looks_again(work(0).id));
    s.enqueue(1, look(0), Origin::Backlog);
    assert!(s.looks_again(work(0).id));
    s
}
/// Whether file 0 looks again, and whether its next run is forced.
fn state(s: &Scheduler) -> (bool, bool) {
    let id = work(0).id;
    (s.looks_again(id), s.state(id).unwrap().0.forced)
}

#[test]
fn it_ends_with_its_result() {
    let mut s = owed();
    let t = start(&mut s, 1);
    assert!(s.selected(t.id, work(0).id).unwrap().second);
    assert_eq!(state(&s), (true, true));
    assert!(s.finish(t.id, End::Completed, [(work(0).id, Report::Accepted)]));
    assert!(!s.looks_again(work(0).id));
    assert_eq!(step(&mut s, 2), Step::Idle(None));
}

#[test]
fn a_listing_with_the_same_key_leaves_it_and_a_new_key_ends_it() {
    for running in [false, true] {
        let mut s = owed();
        if running {
            start(&mut s, 1);
        }
        let mut same = work(0);
        same.revision = 2;
        s.enqueue(2, same, Origin::Backlog);
        assert_eq!(state(&s), (true, true), "running {running}");
        let mut moved = work(0);
        (moved.key, moved.revision) = ("new".into(), 3);
        s.enqueue(3, moved, Origin::Edit);
        assert_eq!(state(&s), (false, false), "running {running}");
    }
}

/// Someone waits for this run, so it is no second look any more.
#[test]
fn a_run_that_somebody_asks_for_replaces_it() {
    for running in [false, true] {
        let mut s = owed();
        if running {
            start(&mut s, 1);
        }
        let mut asked = work(0);
        (asked.revision, asked.forced) = (2, true);
        s.enqueue(2, asked, Origin::Backlog);
        assert_eq!(state(&s), (false, true), "running {running}");
    }
}

#[test]
fn an_edit_that_cancels_it_leaves_it_owed() {
    let mut s = owed();
    let t = start(&mut s, 1);
    s.enqueue(2, work(1), Origin::Edit);
    assert!(matches!(step(&mut s, 2), Step::Cancel(id, _) if id == t.id));
    assert!(s.finish(t.id, End::Cancelled, []));
    assert_eq!(state(&s), (true, true));
    // The edited file goes first.
    assert_eq!(start(&mut s, 3).files, [work(1).id, work(0).id]);
    assert_eq!(state(&s), (true, true));
}

/// `n` files that changed before the start: the first ones run as an edit's
/// do, the rest shares runs (`many`) or catches up.
fn backlog(s: &mut Scheduler, n: u32, slot: Option<usize>) {
    for i in 100..100 + n {
        let mut w = work(i);
        (w.older, w.slot, w.duration_ms) = (true, slot, Some(1_000));
        w.many = i >= 110;
        let origin = [Origin::Edit, Origin::CatchUp][usize::from(i % 2 == 0)];
        s.enqueue(1, w, origin);
    }
}
fn end(s: &mut Scheduler, t: &Tier) {
    let files = t.files.iter().map(|f| (*f, Report::Accepted));
    assert!(s.finish(t.id, End::Completed, files));
}

/// 032-985: nobody waits for what changed before the start, and it can take
/// many minutes.
#[test]
fn it_starts_before_a_long_backlog() {
    for slot in [None, Some(1)] {
        let mut s = owed();
        backlog(&mut s, 2_000, slot);
        let t = start(&mut s, 1);
        assert_eq!(
            (t.files.as_slice(), t.kind),
            (&[work(0).id][..], Kind::Backlog)
        );
        // They do not cut it either.
        let after = step(&mut s, 2);
        assert!(!matches!(after, Step::Cancel(..)), "{after:?}");
        end(&mut s, &t);
        assert!(!s.looks_again(work(0).id));
        assert!(start(&mut s, 3).files.iter().all(|f| f.path >= 100));
    }
}

/// A full host refuses it, and not the older edits, which need no permit.
#[test]
fn a_refused_one_holds_nothing_back() {
    let mut s = owed();
    backlog(&mut s, 20, None);
    let Step::Start(t) = s.step(1, |_| None) else {
        panic!("an older edit waits for a permit")
    };
    assert_eq!((t.kind, t.files.len()), (Kind::Edit, 2));
    assert!(t.files.iter().all(|f| f.path >= 100));
    // No answer yet: older files would take its place for seconds.
    let mut s = owed();
    backlog(&mut s, 20, None);
    let no_answer = || {
        let mut offer = Grant::local(0);
        offer.wait = true;
        Some(offer)
    };
    let wait = |_| no_answer();
    assert!(matches!(s.step(1, wait), Step::Idle(Some(_))));
    // Nor does an edit wait for that.
    s.enqueue(1, work(1), Origin::Edit);
    let Step::Start(t) = s.step(1, wait) else {
        panic!("an edit waits for the pool")
    };
    assert_eq!(t.files[0], work(1).id);
    // The pool takes one ask of a turn, so the next one has no answer.
    let mut s = owed();
    for i in 100..110 {
        let mut w = work(i);
        (w.older, w.many, w.duration_ms) = (true, true, Some(10));
        s.enqueue(1, w, Origin::Edit);
    }
    let mut asked = 0;
    let grant = |_| {
        asked += 1;
        no_answer().filter(|_| asked > 1)
    };
    let Step::Start(t) = s.step(1, grant) else {
        panic!("older edits wait for the pool")
    };
    assert_eq!((t.kind, t.files.len()), (Kind::Edit, 2));
}

#[test]
fn an_edit_goes_first_and_cuts_it_beside_a_long_backlog() {
    let edits = |s: &mut Scheduler, now| {
        for i in 1..=6 {
            let mut w = work(i);
            w.many = i > 2;
            s.enqueue(now, w, Origin::Edit);
        }
    };
    let own = |t: &Tier| t.files.iter().all(|f| (1..=6).contains(&f.path));
    for running in [false, true] {
        let mut s = owed();
        backlog(&mut s, 2_000, None);
        if running {
            let t = start(&mut s, 1);
            edits(&mut s, 2);
            assert_eq!(step(&mut s, 2), Step::Cancel(t.id, Cancel::Backlog));
            assert!(s.finish(t.id, End::Cancelled, []));
        } else {
            edits(&mut s, 2);
        }
        // All of the edit's own tests come first, then the second look.
        let mut left = 6;
        while left > 0 {
            let t = start(&mut s, 3);
            assert!(own(&t), "running {running}: {:?}", t.files);
            left -= t.files.len();
            end(&mut s, &t);
        }
        // After a cut the background keeps away for 20 s.
        let t = start(&mut s, 30_000);
        assert_eq!(t.files, [work(0).id], "running {running}");
    }
}

/// Edits that never stop leave it the turn that the older files have.
#[test]
fn it_has_the_next_turn_beside_edits_that_never_stop() {
    for free in [false, true] {
        let mut s = owed();
        backlog(&mut s, 2_000, None);
        let mut order = vec![];
        for i in 0..10 {
            for n in 0..2 {
                s.enqueue(1, work(5_000 + 2 * i + n), Origin::Edit);
            }
            let Step::Start(t) = s.step(1, |ask| free.then(|| Grant::local(ask.want))) else {
                panic!("an edit waits for a permit")
            };
            order.push(t.files[0].path);
            end(&mut s, &t);
        }
        let turn = order.iter().position(|&p| p < 5_000);
        // A full host refuses it, and the older edit has the turn.
        assert_eq!(turn, Some(4), "{order:?}");
        assert_eq!(order[4] == 0, free, "{order:?}");
    }
}
