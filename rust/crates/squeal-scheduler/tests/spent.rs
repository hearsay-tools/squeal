//! 032-1076: a background run that has only files left with a stored pass ends.
use squeal_scheduler::*;

const LANE: Lane = Lane(0);

fn work(path: u32, revision: u64) -> Work {
    let id = FileId { project: 0, path };
    Work::new(id, format!("k{path}-{revision}"), revision, LANE)
}
fn start(s: &mut Scheduler, now: u64) -> Tier {
    match s.step(now, |ask| Some(Grant::local(ask.want))) {
        Step::Start(tier) => tier,
        other => panic!("expected a tier at {now}, got {other:?}"),
    }
}
/// A background run of three files, the first of which has ended. The keys of
/// the other two have moved, and `found` have a stored result there.
fn bed(found: &[u32]) -> (Scheduler, Tier) {
    bed_with(Origin::Backlog, found, |_, _| ())
}
fn bed_with(origin: Origin, found: &[u32], ask: fn(&mut Scheduler, bool)) -> (Scheduler, Tier) {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    for n in 0..3 {
        s.enqueue(0, work(n, 1), origin);
    }
    ask(&mut s, false);
    let run = start(&mut s, 60_000);
    assert_eq!(run.files.len(), 3);
    ask(&mut s, true);
    s.file_ended(60_001, run.id, work(0, 1).id);
    for &n in found {
        assert!(s.cached(work(n, 2)));
    }
    (s, run)
}

#[test]
fn it_ends_only_when_each_file_left_has_a_stored_pass() {
    let (s, run) = bed(&[1, 2]);
    assert_eq!(run.kind, Kind::Backlog);
    assert!(s.is_spent(run.id, |_| true));
    assert!(!s.is_spent(run.id, |id| id.path != 2), "a stored failure");
    let (s, run) = bed(&[1]);
    assert!(!s.is_spent(run.id, |_| true), "one is still due");
    let (mut s, run) = bed(&[1, 2]);
    s.enqueue(60_002, work(2, 3), Origin::Backlog);
    assert!(!s.is_spent(run.id, |_| true), "one is due again");
}

#[test]
fn it_goes_on_for_somebody_who_asked() {
    let (s, run) = bed_with(Origin::CatchUp, &[1, 2], |_, _| ());
    assert!(!s.is_spent(run.id, |_| true), "an edit's {:?}", run.kind);
    let ids = || (0..3).map(|n| work(n, 1).id);
    type Ask = fn(&mut Scheduler, bool);
    let asks: [(&str, Ask); 4] = [
        ("run --all", |s, running| {
            if !running {
                assert!(s.request(work(1, 1).id, &work(1, 1).key));
            }
        }),
        ("a wait", |s, running| {
            if !running {
                s.promote(1, &[work(1, 1).id], 900_000);
            }
        }),
        ("a retry", |s, running| {
            if !running {
                let mut again = work(1, 1);
                again.forced = true;
                s.enqueue(1, again, Origin::Backlog);
            }
        }),
        ("a wait that joins", |s, running| {
            if running {
                s.note_awaited(work(1, 1).id);
            }
        }),
    ];
    for (name, ask) in asks {
        let mut s = Scheduler::new(Policy::new(1, 10, None));
        ids().for_each(|id| s.enqueue(0, work(id.path, 1), Origin::Backlog));
        ask(&mut s, false);
        let run = start(&mut s, 60_000);
        ask(&mut s, true);
        for id in ids() {
            s.cached(work(id.path, 2));
        }
        assert!(!s.is_spent(run.id, |_| true), "{name}: {:?}", run.kind);
    }
}

/// It counts towards no rest, takes no rank and has no quiet time after it.
#[test]
fn its_end_is_no_cut_by_an_edit() {
    let (mut s, run) = bed(&[1, 2]);
    s.end_spent(run.id);
    let ended = work(0, 1).id;
    assert_eq!(s.rests_if_refused(run.id, ended), None);
    s.enqueue(60_002, work(7, 1), Origin::Backlog);
    // No second cut, also not by an edit in this moment.
    assert!(!s.edit_comes(60_002, run.id, LANE));
    assert!(!s.is_spent(run.id, |_| true));
    assert!(s.finish(run.id, End::Cancelled, [(ended, Report::Unstable)]));
    assert_eq!(s.state(ended).unwrap().1, Phase::Queued);
    for n in [1, 2] {
        assert_eq!(s.state(work(n, 2).id).unwrap().1, Phase::Settled);
    }
    let next = start(&mut s, 60_003);
    assert_eq!(next.files, [ended, work(7, 1).id]);
}

/// A test that moves its own key in each such run still rests some day.
#[test]
fn refused_runs_that_end_so_do_not_go_on_for_ever() {
    let mut s = Scheduler::new(Policy::new(1, 10, None));
    let own = work(0, 1).id;
    let runs = (0..20).position(|n| {
        let now = 60_000 * (n + 1);
        s.enqueue(now, work(0, 1), Origin::Backlog);
        s.enqueue(now, work(1, 2 * n + 1), Origin::Backlog);
        let run = start(&mut s, now);
        s.file_ended(now, run.id, own);
        s.cached(work(1, 2 * n + 2));
        assert!(s.is_spent(run.id, |_| true));
        s.end_spent(run.id);
        s.finish(run.id, End::Cancelled, [(own, Report::Unstable)]);
        s.rests(own)
    });
    assert_eq!(runs, Some(8));
}
