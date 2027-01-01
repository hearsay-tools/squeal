//! 032-1353: an edit cuts the run of a named check as it cuts a run of its
//! own, unless the check has low priority or its runner cannot cancel.
use squeal_scheduler::*;

const EDIT: Moment = Moment::Edit { quiet_ms: 0 };

fn work(path: u32, key: &str, ms: u64) -> Work {
    Work {
        duration_ms: Some(ms),
        group: Some(1),
        ..Work::new(
            FileId { project: 0, path },
            format!("{path}{key}"),
            1,
            Lane(0),
        )
    }
}
/// One run of a check with the files 1 and 2, each of so many ms.
fn running(cuts: bool, moment: Moment, slot: Option<usize>, ms: u64) -> (Scheduler, Tier) {
    let mut s = Scheduler::new(Policy::new(4, 50, None));
    s.configure_group(
        1,
        Group {
            cuts,
            ..Group::slow(moment, 2)
        },
    );
    s.set_idle(true);
    for path in [1, 2] {
        let work = Work {
            slot,
            ..work(path, "old", ms)
        };
        s.enqueue(0, work, Origin::Backlog);
    }
    let Step::Start(run) = step(&mut s, 0) else {
        panic!("no run")
    };
    assert_eq!((run.kind, run.files.len()), (Kind::Slow, 2));
    (s, run)
}
fn step(s: &mut Scheduler, now: u64) -> Step {
    s.step(now, |ask| Some(Grant::local(ask.want)))
}
fn edit(s: &mut Scheduler, path: u32, slot: Option<usize>) {
    let work = Work {
        slot,
        ..work(path, "new", 1_000)
    };
    s.enqueue(10, work, Origin::Edit);
}

#[test]
fn an_edit_of_all_that_still_runs_cuts_a_named_check() {
    for moment in [EDIT, Moment::Pause] {
        let (mut s, run) = running(true, moment, None, 1_000);
        edit(&mut s, 1, None);
        assert!(matches!(step(&mut s, 10), Step::Idle(_)), "2 still counts");
        assert!(s.file_ended(11, run.id, run.files[1]));
        assert_eq!(step(&mut s, 11), Step::Cancel(run.id, Cancel::Superseded));
        // What had ended counts, the other one runs again at its new key.
        assert!(s.finish(run.id, End::Cancelled, [(run.files[1], Report::Accepted)]));
        let Step::Start(next) = step(&mut s, 12) else {
            panic!("no second run")
        };
        assert_eq!(next.files, [run.files[0]]);
        assert_eq!(s.selected(next.id, next.files[0]).unwrap().key, "1new");
    }
}

#[test]
fn nothing_cuts_a_check_of_low_priority_or_of_a_runner_that_cannot_cancel() {
    for (cuts, slot) in [(false, None), (true, Some(5))] {
        let (mut s, run) = running(cuts, EDIT, slot, 90_000);
        edit(&mut s, 1, slot);
        edit(&mut s, 2, slot);
        edit(&mut s, 3, slot);
        for now in [10, 200_000] {
            assert!(
                matches!(step(&mut s, now), Step::Idle(_)),
                "{cuts} {slot:?}"
            );
        }
        assert!(s.finish(run.id, End::Completed, []));
    }
}

/// An edit of another file waits for the run, but not for a long one.
#[test]
fn a_named_check_yields_to_an_edit_if_more_than_30_s_are_left() {
    let (mut s, run) = running(true, EDIT, None, 60_000);
    edit(&mut s, 3, None);
    assert_eq!(step(&mut s, 10), Step::Cancel(run.id, Cancel::Yield));

    let (mut s, run) = running(true, EDIT, None, 1_000);
    edit(&mut s, 3, None);
    assert!(matches!(step(&mut s, 10), Step::Idle(_)));
    assert!(matches!(step(&mut s, 20_000), Step::Idle(_)));
    assert_eq!(step(&mut s, 31_500), Step::Cancel(run.id, Cancel::Yield));

    // It would start at the next pause only.
    let (mut s, _) = running(true, Moment::Pause, None, 60_000);
    edit(&mut s, 3, None);
    assert!(matches!(step(&mut s, 10), Step::Idle(_)));
}
