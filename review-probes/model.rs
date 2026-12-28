//! Independent black-box probe for 032-1109. Copy unchanged to base and head.
use std::collections::{BTreeMap, BTreeSet};
use squeal_scheduler::*;

struct Rng(u64);
impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}
fn work(path: u32, key: u64, lane: u32, project: u32) -> Work {
    Work::new(FileId { project, path }, format!("k{path}-{key}"), key + 1, Lane(lane))
}
fn step(s: &mut Scheduler, now: &mut u64) -> Option<Tier> {
    for _ in 0..100 {
        match s.step(*now, |a| Some(Grant::local(a.want))) {
            Step::Start(t) => return Some(t),
            Step::Idle(Some(at)) => *now = (*now + 1).max(at),
            Step::Idle(None) => return None,
            Step::Cancel(_, _) => panic!("a running tier must be explicitly finished"),
        }
    }
    panic!("scheduler wake did not advance");
}
fn accept(s: &mut Scheduler, run: &Tier, reports: &[(FileId, Report)],
          seen: &mut BTreeSet<(FileId, String)>, accepted: &mut u64) {
    for (id, report) in reports {
        if *report == Report::Accepted {
            let selected = s.selected(run.id, *id).unwrap();
            assert_eq!(s.state(*id).unwrap().0.key, selected.key,
                       "caller must not accept stale evidence");
            assert!(seen.insert((*id, selected.key.clone())),
                    "duplicate acceptance without an explicit force: {:?}", selected);
            *accepted += 1;
        }
    }
}
#[test]
fn random_sequences_20000() {
    let mut rng = Rng(0x1109_cafe_4b1d_77e5);
    let mut accepted = 0;
    let mut cuts = 0;
    let mut rekeys = 0;
    let mut forced = 0;
    let mut refusals = 0;
    let mut partials = 0;
    let mut idle_wakes = 0;
    for sequence in 0..20_000 {
        let n = 4 + rng.next(13) as u32;
        let width = 1 + rng.next(4) as usize;
        let lanes = 1 + rng.next(3) as u32;
        let projects = 1 + rng.next(3) as u32;
        let mut s = Scheduler::new(Policy::new(1, width, None));
        let mut current = BTreeMap::new();
        let mut seen = BTreeSet::new();
        let mut now = 0;
        for path in 0..n {
            let w = work(path, 0, path % lanes, path % projects);
            s.enqueue(now, w.clone(), Origin::Backlog);
            current.insert(w.id, w);
        }
        // Bounded random sequences; every kind is exercised across the corpus.
        for cycle in 0..(8 + rng.next(17)) {
            now += 30_000;
            s.note_revision(now);
            let Some(run) = step(&mut s, &mut now) else { break };
            assert_eq!(run.files.iter().collect::<BTreeSet<_>>().len(), run.files.len());
            // One tier must not contain files from different lanes or runner parts.
            assert!(run.files.iter().all(|id| current[id].lane == run.lane));
            let selected: Vec<_> = run.files.iter().map(|id| s.selected(run.id, *id).unwrap().clone()).collect();
            let do_cut = rng.next(4) != 0 && run.kind == Kind::Backlog;
            let changed = if rng.next(3) == 0 {
                // A genuine edit of a selected file replaces the frozen work.
                let mut w = selected[rng.next(selected.len() as u64) as usize].clone();
                w.key = format!("k{}-s{sequence}-c{cycle}", w.id.path);
                w.revision += cycle + 2;
                w.edited = true;
                w.priority = Priority::Edited;
                s.enqueue(now + 1, w.clone(), Origin::Edit);
                current.insert(w.id, w.clone());
                rekeys += 1;
                Some(w.id)
            } else { None };
            let cut = do_cut && s.edit_comes(now + 2, run.id, run.lane);
            cuts += u64::from(cut);
            let mut reports = Vec::new();
            for w in &selected {
                if Some(w.id) == changed { continue; }
                let choice = rng.next(8);
                if cut && choice < 4 { continue; }
                if choice == 6 {
                    reports.push((w.id, Report::Unstable));
                    refusals += 1;
                } else {
                    s.file_ended(now + 3, run.id, w.id);
                    reports.push((w.id, Report::Accepted));
                }
            }
            if cut && reports.len() < run.files.len() && !reports.is_empty() { partials += 1; }
            // A completed run reports every unchanged file: absence on a normal
            // completed run correctly means unknown, not loss in this scheduler.
            if !cut {
                for w in &selected {
                    if Some(w.id) != changed && !reports.iter().any(|r| r.0 == w.id) {
                        reports.push((w.id, Report::Accepted));
                    }
                }
            }
            accept(&mut s, &run, &reports, &mut seen, &mut accepted);
            assert!(s.finish(run.id, if cut { End::Cancelled } else { End::Completed }, reports));
            assert!(!s.finish(run.id, End::Completed, []), "run closed twice");
            if rng.next(5) == 0 {
                // Explicit forced reruns may repeat one accepted key by design.
                let id = *current.keys().nth(rng.next(current.len() as u64) as usize).unwrap();
                let mut w = current[&id].clone();
                w.forced = true;
                w.edited = true;
                w.revision += cycle + 2;
                seen.remove(&(id, w.key.clone()));
                s.enqueue(now + 4, w.clone(), Origin::Edit);
                current.insert(id, w);
                forced += 1;
            }
            if rng.next(5) == 0 {
                // Named work keeps its request while unrelated files are cut.
                let id = *current.keys().nth(rng.next(current.len() as u64) as usize).unwrap();
                s.promote(now + 5, &[id], u64::MAX);
            }
        }
        // Quiet is terminal: no extra enqueues, no dropped or unknown current work.
        s.release_all();
        for _ in 0..500 {
            now += 700_000;
            let Some(run) = step(&mut s, &mut now) else { break };
            let reports: Vec<_> = run.files.iter().map(|id| (*id, Report::Accepted)).collect();
            accept(&mut s, &run, &reports, &mut seen, &mut accepted);
            assert!(s.finish(run.id, End::Completed, reports));
            idle_wakes += 1;
        }
        assert_eq!(s.running().count(), 0, "sequence {sequence}");
        for (id, expected) in &current {
            let (actual, phase) = s.state(*id).unwrap();
            assert_eq!(phase, Phase::Settled, "lost file in sequence {sequence}: {id:?}");
            assert_eq!(actual.key, expected.key, "wrong key in sequence {sequence}");
        }
    }
    println!("MODEL sequences=20000 accepted={accepted} cuts={cuts} rekeys={rekeys} forced={forced} refusals={refusals} partials={partials} quiet_runs={idle_wakes}");
}

#[test]
fn equal_tie_turns_and_priority() {
    let mut global_max_wait = 0;
    let mut uncovered = 0;
    for n in 2..40u32 {
        for width in 1..=4usize {
            let mut s = Scheduler::new(Policy::new(1, width, None));
            let mut first = BTreeMap::new();
            for path in 0..n { s.enqueue(0, work(path, 0, 0, 0), Origin::Backlog); }
            let limit = 2 * n as u64 + 2;
            for cycle in 0..limit {
                let mut now = cycle * 30_000;
                s.note_revision(now);
                let run = step(&mut s, &mut now).unwrap();
                for &id in &run.files { first.entry(id).or_insert(cycle); }
                assert!(s.edit_comes(now + 1, run.id, Lane(0)));
                assert!(s.finish(run.id, End::Cancelled, []));
            }
            uncovered += n as usize - first.len();
            global_max_wait = global_max_wait.max(first.values().copied().max().unwrap_or(0));
            let mut now = limit * 30_000;
            for _ in 0..n + 1 {
                if let Some(run) = step(&mut s, &mut now) {
                    s.finish(run.id, End::Completed, run.files.iter().map(|id| (*id, Report::Accepted)));
                }
            }
            assert_eq!(s.unfinished().count(), 0);
        }
    }
    println!("TURNS max_cuts_before_first_turn={global_max_wait} files_without_turn_during_cuts={uncovered}");
    // These are semantic priorities, independent of seq and candidate ordering.
    let mut s = Scheduler::new(Policy::new(1, 1, None));
    for path in 0..20 { s.enqueue(0, work(path, 0, 0, 0), Origin::Backlog); }
    let mut fail = work(20, 0, 0, 0);
    fail.priority = Priority::Failing;
    s.enqueue(0, fail.clone(), Origin::Backlog);
    let mut now = 0;
    assert_eq!(step(&mut s, &mut now).unwrap().files, [fail.id]);
    println!("PRIORITIES failing_before_untouched_backlog=pass");
}

#[test]
fn a_refused_report_stays_at_the_front() {
    let mut s = Scheduler::new(Policy::new(1, 2, None));
    for path in 0..5 { s.enqueue(0, work(path, 0, 0, 0), Origin::Backlog); }
    let mut now = 0;
    let run = step(&mut s, &mut now).unwrap();
    assert!(s.edit_comes(1, run.id, Lane(0)));
    s.finish(run.id, End::Cancelled, [(work(0, 0, 0, 0).id, Report::Unstable)]);
    now = 30_000;
    let next = step(&mut s, &mut now).unwrap();
    assert_eq!(next.files[0], work(0, 0, 0, 0).id,
               "a refused report is evidence and must keep its place");
}

#[test]
fn an_uncut_return_does_not_rotate() {
    let mut s = Scheduler::new(Policy::new(1, 2, None));
    for path in 0..5 { s.enqueue(0, work(path, 0, 0, 0), Origin::Backlog); }
    let mut now = 0;
    let run = step(&mut s, &mut now).unwrap();
    s.finish(run.id, End::Cancelled, []);
    let next = step(&mut s, &mut now).unwrap();
    assert_eq!(next.files, run.files,
               "rotation requires an edit-triggered backlog cut");
}

#[test]
fn a_many_edit_keeps_its_front_after_a_cut() {
    let mut s = Scheduler::new(Policy::new(1, 4, None));
    for path in 0..8 {
        let mut w = work(path, 0, 0, 0);
        w.many = true;
        w.duration_ms = Some(1);
        s.enqueue(0, w, Origin::Edit);
    }
    let mut now = 0;
    let run = step(&mut s, &mut now).unwrap();
    assert_eq!(run.kind, Kind::Backlog);
    assert!(run.many);
    assert!(s.edit_comes(1, run.id, Lane(0)));
    s.finish(run.id, End::Cancelled, []);
    now = 30_000;
    let next = step(&mut s, &mut now).unwrap();
    assert_eq!(next.files[0], run.files[0],
               "edit files must keep their place even in a broad backlog tier");
}
