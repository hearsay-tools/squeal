//! Real permits and marks seen from other processes: two registrations, a
//! sibling surviving retirement, holders elsewhere, every release, idle
//! parking, one clock origin, and TypeScript 0.1.812's pool beside it.

use std::time::{Duration, Instant};

use squeal_daemon::host_pool::runtime::CpuSource;
use squeal_daemon::host_pool::thread::{Health, Submitted};
use squeal_presence::host::read_record;
use squeal_scheduler::{Allocation, Kind, Tier};

use crate::common::{Child, Runtime, busy_elsewhere, hold_elsewhere, mark_json, wall_ms};
use crate::rig::{ack, ask, config, offer};
use crate::started::Started;

fn local(tier: Option<Tier>) -> usize {
    match tier.expect("granted").allocation {
        Allocation::Local(n) => n,
        other => panic!("{other:?}"),
    }
}

/// Indices of `rt`'s first `n` permits whose holder row names `id`.
fn held_by(rt: &Runtime, n: usize, id: &str) -> Vec<usize> {
    (0..n)
        .filter(|&i| {
            let record = read_record(&rt.permit(i));
            record["worktreeId"].as_str() == Some(id)
                && record["pid"].as_i64() == Some(i64::from(std::process::id()))
        })
        .collect()
}

#[test]
fn two_registrations_hold_real_permits_and_a_sibling_survives_retirement() {
    let rt = Runtime::new("rt-two");
    let mut s = Started::new(8, CpuSource::Absent);
    let (mut a, mut b) = (s.admit(), s.admit());
    let before = wall_ms();
    assert_eq!(s.register(&a, &rt, config("a", 4)), Submitted::Queued);
    assert_eq!(s.register(&b, &rt, config("b", 4)), Submitted::Queued);
    let checkpoint = ask(Kind::Batch, 2, 1);
    assert_eq!(local(s.launch(&mut a, checkpoint, 2, 3_000)), 2);
    assert_eq!(local(s.launch(&mut b, checkpoint, 2, 3_000)), 2);
    let all: Vec<usize> = (0..4).collect();
    assert_eq!(busy_elsewhere(&rt, &all), all, "four real permits held");
    let (of_a, of_b) = (held_by(&rt, 4, "a"), held_by(&rt, 4, "b"));
    assert_eq!((of_a.len(), of_b.len()), (2, 2), "{of_a:?} {of_b:?}");
    for id in ["a", "b"] {
        let mark = mark_json(&rt, id).expect("a mark");
        assert_eq!(mark["grant"].as_i64(), Some(2), "{id}");
    }
    for i in 0..4 {
        // Holder rows: this process, the stored id, the real wall clock.
        let since = read_record(&rt.permit(i))["since"].as_i64().unwrap();
        assert!((before..=wall_ms()).contains(&since), "wall clock: {since}");
    }
    assert_eq!(s.x().snapshot().stats.claims, 2, "claims, not processes");

    // `a` retires mid-run (no ack): its permits come back, `b` keeps its own.
    drop(a);
    assert!(s.until(3_000, |_| rt.mark_path("a").metadata().is_err()));
    assert_eq!(
        busy_elsewhere(&rt, &all),
        of_b,
        "the sibling's charge stays"
    );
    assert_eq!(held_by(&rt, 4, "b"), of_b);
    assert_eq!(mark_json(&rt, "b").unwrap()["grant"].as_i64(), Some(2));
    // The survivor still plans and is still served after the retirement.
    ack(&mut b, s.now());
    assert!(s.until(3_000, |_| busy_elsewhere(&rt, &all).is_empty()));
    assert_eq!(local(s.launch(&mut b, ask(Kind::Batch, 4, 1), 4, 3_000)), 4);
    assert_eq!(busy_elsewhere(&rt, &all), all);
    ack(&mut b, s.now());
    drop(b);
    assert!(s.until(3_000, |x| x.snapshot().tracked == 0));
    assert_eq!(s.finish(3_000), Ok(Health::Ended));
    assert!(busy_elsewhere(&rt, &all).is_empty(), "no permit leaks");
    assert!(rt.mark_path("b").metadata().is_err(), "the mark is cleared");
}

#[test]
fn a_holder_elsewhere_bounds_the_grant_and_its_exit_is_seen() {
    let rt = Runtime::new("rt-elsewhere");
    let mut s = Started::new(8, CpuSource::Absent);
    let mut a = s.admit();
    s.register(&a, &rt, config("a", 4));
    let holder = hold_elsewhere(&rt, &[0, 1, 2]);
    assert_eq!(local(s.launch(&mut a, ask(Kind::Batch, 4, 1), 4, 3_000)), 1);
    assert_eq!(held_by(&rt, 4, "a"), [3]);
    assert_eq!(mark_json(&rt, "a").unwrap()["grant"].as_i64(), Some(1));
    ack(&mut a, s.now());
    holder.kill();
    assert_eq!(local(s.launch(&mut a, ask(Kind::Batch, 4, 1), 4, 3_000)), 4);
    ack(&mut a, s.now());
    drop(a);
    assert_eq!(s.finish(3_000), Ok(Health::Ended));
    assert!(busy_elsewhere(&rt, &[0, 1, 2, 3]).is_empty());
}

#[test]
fn an_idle_runtime_parks_with_no_timer() {
    let rt = Runtime::new("rt-idle");
    let s = Started::new(4, CpuSource::Absent);
    let mut a = s.admit();
    s.register(&a, &rt, config("a", 2));
    assert_eq!(local(s.launch(&mut a, ask(Kind::Batch, 2, 1), 2, 3_000)), 2);
    ack(&mut a, s.now());
    assert!(s.until(3_000, |x| {
        let snap = x.snapshot();
        snap.stats.releases >= 1 && snap.last.is_some_and(|r| r.next.is_none())
    }));
    let before = s.x().snapshot();
    std::thread::sleep(Duration::from_millis(400));
    let after = s.x().snapshot();
    assert_eq!(after.rounds, before.rounds, "no timer churn while idle");
    assert!(
        after.untimed >= 1 && after.parks == before.parks,
        "{after:?}"
    );
}

/// The agent's deadlines come from the owners' origin: an unrenewed stage
/// lapses on the 250 ms interest the owner's own clock started, not earlier.
#[test]
fn one_clock_origin_for_owners_and_the_agent() {
    let rt = Runtime::new("rt-origin");
    let s = Started::new(4, CpuSource::Absent);
    let mut a = s.admit();
    s.register(&a, &rt, config("a", 2));
    assert!(s.until(2_000, |x| x.snapshot().counts.registrations == 1));
    let offered = Instant::now();
    assert!(offer(&mut a, s.now(), ask(Kind::Batch, 2, 1)).unwrap().wait);
    assert!(s.until(2_000, |x| x.snapshot().stats.releases == 1));
    let lapsed = offered.elapsed();
    assert!(
        lapsed >= Duration::from_millis(240),
        "lapsed after {lapsed:?}"
    );
    let round = s.x().snapshot().last.unwrap();
    assert!(
        round.now <= s.now() && s.now() < round.now + 2_000,
        "{round:?}"
    );
    assert!(busy_elsewhere(&rt, &[0, 1]).is_empty());
}

#[test]
#[ignore = "needs SQUEAL_NODE and the TypeScript tree"]
fn ts_typescript_pool_reads_the_runtime_marks_and_permits() {
    let rt = Runtime::new("rt-ts");
    let mut s = Started::new(8, CpuSource::Absent);
    let mut a = s.admit();
    s.register(&a, &rt, config("rs-wt", 9));
    assert_eq!(local(s.launch(&mut a, ask(Kind::Batch, 5, 1), 5, 3_000)), 5);
    let dir = rt.pool().to_string_lossy().into_owned();
    let mut ts = Child::ts(&[&dir, "ts-wt", "9", "10"]);
    assert_eq!(ts.expect("ready"), "ready");
    ts.say("acquire 9 1 checkpoint");
    assert_eq!(
        ts.expect("grant "),
        "grant 4",
        "TypeScript reads Rust's permits"
    );
    let all: Vec<usize> = (0..9).collect();
    assert_eq!(busy_elsewhere(&rt, &all), all, "none free, none held twice");
    ts.kill();
    assert_eq!(busy_elsewhere(&rt, &all), held_by(&rt, 9, "rs-wt"));
    ack(&mut a, s.now());
    drop(a);
    assert_eq!(s.finish(3_000), Ok(Health::Ended));
    assert!(busy_elsewhere(&rt, &all).is_empty());
}
