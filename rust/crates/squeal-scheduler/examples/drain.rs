//! Scheduler CPU probe, synthetic node:test slots, no runner or store. From rust/:
//! cargo run --release --locked -p squeal-scheduler --example drain
//! To compare, copy this example into the same path on 81a980abab and build there too.
use squeal_scheduler::*;
use std::{collections::VecDeque, hint::black_box, time::Instant};

fn file(i: u32, revision: u64, lanes: u32, slot: bool) -> Work {
    let mut w = Work::new(
        FileId {
            project: 0,
            path: i,
        },
        format!("key-{revision}-{i}"),
        revision,
        Lane(i % lanes),
    );
    w.slot = slot.then_some(1);
    w.duration_ms = Some(10 + (u64::from(i) * 7919) % 100);
    w.priority = match i % 5 {
        0 => Priority::Failing,
        1 => Priority::Edited,
        2 => Priority::Direct,
        3 => Priority::Transitive,
        _ => Priority::NeverRun,
    };
    w
}

fn measure(case: &str, n: u32) {
    let mut s = Scheduler::new(Policy::new(4, 64, None));
    let lanes = if case == "mixed" { 4 } else { 1 };
    let slot = case != "tier64";
    let parallel = matches!(case, "mixed" | "four" | "accounted");
    if case == "accounted" {
        s.configure_group(0, Group::slow(Moment::Pause, 2));
    }
    let start = Instant::now();
    for i in 0..n {
        s.enqueue(0, file(i, 1, lanes, slot), Origin::Backlog);
    }
    let enqueue = start.elapsed();
    let mut active = VecDeque::new();
    let mut starts = 0;
    let mut count = 0;
    let mut offers = 0;
    let start = Instant::now();
    if case == "rekey" {
        for i in 0..n {
            s.enqueue(1000, file(i, 2, lanes, slot), Origin::EditCatchUp);
        }
        s.release_catch_up(Some(2));
    } else {
        loop {
            let now = if parallel {
                1000 + u64::from(count)
            } else {
                1000
            };
            let step = s.step(now, |a| {
                offers += 1;
                (case != "deny").then(|| Grant::local(a.want))
            });
            match step {
                Step::Start(t) => {
                    starts += 1;
                    if slot {
                        assert_eq!(t.files.len(), 1);
                    }
                    if case == "first" {
                        black_box(t);
                        break;
                    }
                    active.push_back(t);
                    if parallel {
                        continue;
                    }
                }
                Step::Idle(_) if active.is_empty() => break,
                Step::Idle(_) => (),
                Step::Cancel(..) => panic!(),
            }
            let t = active.pop_front().unwrap();
            if case == "accounted" {
                // Additional scheduler calls made around a save. Not an engine run.
                assert!(s.answered(t.id));
                black_box(s.slots_go_on(now));
                assert!(!s.edit_is_due(now));
                s.took(t.id, 100);
            }
            count += t.files.len() as u32;
            s.finish(
                t.id,
                End::Completed,
                t.files.into_iter().map(|id| (id, Report::Accepted)),
            );
        }
        if !matches!(case, "first" | "deny") {
            assert_eq!(count, n);
        }
    }
    println!(
        "{case},{n},{},{},{starts},{offers}",
        start.elapsed().as_nanos(),
        enqueue.as_nanos()
    );
}

fn main() {
    println!("case,files,ns,enqueue_ns,starts,offers");
    if std::env::args().nth(1).as_deref() == Some("--controls") {
        for n in [8, 500, 2000, 10000] {
            for case in ["first", "deny", "rekey"] {
                measure(case, n);
            }
        }
        return;
    }
    for n in [8, 500, 2000, 10000] {
        for case in [
            "first",
            "deny",
            "rekey",
            "tier64",
            "slot1",
            "four",
            "mixed",
            "accounted",
        ] {
            if n < 10000 || !matches!(case, "four" | "mixed" | "accounted") {
                measure(case, n);
            }
        }
    }
}
