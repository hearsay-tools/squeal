//! Two projects whose setups are both broken. Neither starts the other for ever.
use super::*;
use std::collections::BTreeMap;

/// Runs what there is for 200 steps, each run for `long` steps, and every setup
/// writes a file as it starts. `late`: the engine hears of it after the end.
/// `beside` is queued at the first start. The starts of each project.
fn starts(
    s: &mut Scheduler,
    (from, long, late): (u64, u64, bool),
    mut beside: Vec<Work>,
) -> BTreeMap<u32, usize> {
    let (mut open, mut starts) = (Vec::<(u64, Tier)>::new(), BTreeMap::new());
    let (mut most, both) = (0, !beside.is_empty());
    for now in from..from + 200 {
        while let Some(tier) = next(s, now) {
            *starts.entry(tier.files[0].project).or_default() += 1;
            open.push((now + long, tier));
            if !late {
                s.note_revision(now);
            }
            (beside.drain(..)).for_each(|w| s.enqueue(now, w, Origin::Edit));
        }
        most = most.max(open.len());
        if open.first().is_some_and(|(end, _)| *end <= now) {
            fails(s, &open.remove(0).1);
            if late {
                s.note_late_revision(now);
            }
        }
    }
    assert!(open.is_empty());
    assert!(!both || most == 2, "they never ran beside each other");
    starts
}

/// The second start comes after the last of them, so it knows every edit.
#[test]
fn no_second_start_while_another_one_is_open() {
    let mut s = scheduler();
    s.enqueue(0, work(100, Some(1)), Origin::Edit);
    let other = next(&mut s, 1).unwrap();
    s.enqueue(1, work(0, FAST), Origin::Edit);
    let one = next(&mut s, 1).unwrap();
    s.note_revision(2);
    fails(&mut s, &one);
    assert_eq!(next(&mut s, 3), None);
    s.note_revision(4);
    fails(&mut s, &other);
    assert_eq!(queued(&s), [0, 100]);
}

/// Each writes a file while the other one runs or waits. The fast queue gives
/// them turns, and two checks run beside each other.
#[test]
fn two_broken_setups_that_write_files_do_not_start_each_other() {
    let twice = BTreeMap::from([(0, 2), (1, 2)]);
    let six = |first, group| (first..first + 6).map(move |n| work(n, group));
    for (late, group) in [
        (false, FAST),
        (true, FAST),
        (false, Some(1)),
        (true, Some(1)),
    ] {
        let mut s = scheduler();
        six(100, group).for_each(|w| s.enqueue(0, w, Origin::Edit));
        let mut beside: Vec<_> = six(0, FAST).collect();
        if group.is_none() {
            beside.drain(..).for_each(|w| s.enqueue(0, w, Origin::Edit));
        }
        for round in 0..3 {
            let from = round * 1_000 + 1;
            let got = starts(&mut s, (from, 3, late), std::mem::take(&mut beside));
            assert_eq!(got, twice, "{group:?} late {late} round {round}");
            // The next edit brings every file back.
            s.note_revision(from + 500);
            assert_eq!(queued(&s).len(), 12);
        }
    }
}

/// The first of them that breaks says that the other one may be broken too.
#[test]
fn two_setups_that_worked_and_break_together_do_not_start_each_other() {
    for late in [false, true] {
        let mut s = scheduler();
        let edit = |s: &mut Scheduler, key: &str, at| {
            for n in [0, 1, 2, 3, 100, 101, 102, 103] {
                let mut work = work(n, FAST);
                (work.key, work.revision) = (format!("{key}{n}"), at);
                s.enqueue(at, work, Origin::Edit);
            }
        };
        edit(&mut s, "a", 1);
        while let Some(tier) = next(&mut s, 2) {
            passes(&mut s, &tier, false);
        }
        s.note_revision(3);
        edit(&mut s, "b", 3);
        assert_eq!(
            starts(&mut s, (4, 1, late), Vec::new()),
            BTreeMap::from([(0, 2), (1, 2)])
        );
    }
}

/// The start of one is no reason to lose an edit for the other one.
#[test]
fn an_edit_during_the_first_start_of_either_gets_a_start() {
    let mut s = scheduler();
    for n in [0, 1, 100, 101] {
        s.enqueue(0, work(n, FAST), Origin::Edit);
    }
    let mut seen = BTreeSet::new();
    for now in [10, 20, 30] {
        let tier = next(&mut s, now).unwrap();
        let first = seen.insert(tier.files[0]);
        if first {
            s.note_revision(now + 1);
        }
        fails(&mut s, &tier);
        assert_eq!(queued(&s).contains(&tier.files[0].path), first);
    }
    assert_eq!(seen.len(), 2);
}

/// The setup writes a module that its tests import, so their key moves each time.
/// That is no reason of its own for a start: a healthy setup would give the same.
#[test]
fn a_broken_setup_that_writes_what_its_tests_read_starts_twice() {
    for late in [false, true] {
        let mut s = scheduler();
        let keyed = |n: u32, round: u64| {
            let mut work = work(n, FAST);
            work.key = format!("k{n}-{round}");
            work.revision = round;
            work
        };
        (0..4).for_each(|n| s.enqueue(0, keyed(n, 1), Origin::Edit));
        let mut starts = 0;
        for round in 2..50 {
            let Some(tier) = next(&mut s, round) else {
                continue;
            };
            starts += 1;
            if late {
                fails(&mut s, &tier);
                s.note_late_revision(round);
            } else {
                s.note_revision(round);
            }
            (0..4).for_each(|n| s.enqueue(round, keyed(n, round), Origin::Edit));
            if !late {
                fails(&mut s, &tier);
            }
        }
        assert_eq!(starts, 2, "late: {late}");
        assert!(s.held_by_setup().eq((0..4).map(id)));
        // The next edit, and a request, each bring it back at the present key.
        let now = 60;
        let (_, key) = (0, s.state(id(1)).map(|(w, _)| w.key.clone()).unwrap());
        assert!(s.request(id(1), &key));
        let tier = next(&mut s, now).expect("somebody asked");
        fails(&mut s, &tier);
        s.note_revision(now + 1);
        (0..4).for_each(|n| s.enqueue(now + 1, keyed(n, 90), Origin::Edit));
        let tier = next(&mut s, now + 2).expect("an edit");
        passes(&mut s, &tier, true);
    }
}
