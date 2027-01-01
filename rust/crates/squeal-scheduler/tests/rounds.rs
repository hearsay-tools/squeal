//! 032-1383. A run without a grant takes as many files as its processes end
//! together, where more of them wait than one run holds.
use squeal_scheduler::*;

fn runs(files: u32, own: Option<usize>, batch: bool) -> Vec<usize> {
    let mut s = Scheduler::new(Policy::new(4, 200, None));
    for path in 0..files {
        let id = FileId { project: 0, path };
        let mut w = Work::new(id, format!("k{path}"), 1, Lane(0));
        w.duration_ms = Some(100);
        w.priority = Priority::Direct;
        w.own_workers = own;
        s.enqueue(0, w, Origin::Edit);
    }
    if batch {
        let named: Vec<_> = (0..files).map(|path| FileId { project: 0, path }).collect();
        s.promote(0, &named, 60_000);
    }
    let mut runs = vec![];
    while s.queued().next().is_some() {
        // The pool has no place left.
        let Step::Start(t) = s.step(0, |_| None) else {
            panic!("a run without a grant starts")
        };
        assert_eq!(t.allocation, Allocation::Unleased);
        runs.push(t.files.len());
        let ends = t.files.iter().map(|&id| (id, Report::Accepted));
        assert!(s.finish(t.id, End::Completed, ends));
    }
    runs
}

#[test]
fn no_file_of_a_large_edit_waits_for_a_second_round() {
    for batch in [false, true] {
        // Four CPUs: Vitest takes three processes. The last four stay together.
        assert_eq!(
            runs(25, Some(3), batch),
            [3, 3, 3, 3, 3, 3, 3, 4],
            "{batch}"
        );
        assert_eq!(runs(5, Some(3), batch), [3, 2], "{batch}");
    }
}

#[test]
fn a_small_edit_and_other_widths_keep_the_size_of_a_tier() {
    for batch in [false, true] {
        assert_eq!(runs(4, Some(3), batch), [4]);
        for own in [None, Some(1), Some(2), Some(4), Some(15)] {
            assert_eq!(runs(9, own, batch), [4, 4, 1], "{own:?} {batch}");
        }
    }
}
