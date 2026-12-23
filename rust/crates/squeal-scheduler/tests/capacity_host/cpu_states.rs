//! The three CPU-source states, the floor and a clone's split samples.

use super::policy::{T, ask, config, mark, src, take};
use squeal_scheduler::capacity::host::*;

#[test]
fn without_a_tree_there_is_no_cpu_gate_no_cores_and_no_edit_mark() {
    let mut c = config("a", 7);
    c.log = true;
    let mut pool = Pool::new(c, None, src(&[Some(9.0); 4]).map(|b| b as _), T);
    let mut hot = mark("f", 0, 0, None);
    hot.cores = Some(50.0);
    let s = take(&mut pool, ask(10, 1, Kind::Backlog), &[hot.clone()], 7, T);
    assert_eq!(
        (s.grant, s.mark.cores, s.log.clone()),
        (6, None, None),
        "ceiling 6 sizes the share"
    );
    assert!(pool.running(2, T).is_none());
    assert_eq!(pool.gate().unwrap().busy_cores, None);
    assert_eq!(pool.release(s.lease.unwrap(), T), Some(Update::Clear));
    let none = take(&mut pool, ask(2, 1, Kind::Backlog), &[hot], 0, T);
    assert_eq!((none.grant, pool.refusal()), (0, Some(Refusal::Queue)));
}

#[test]
fn a_tree_without_a_host_refuses_at_the_ceiling_without_a_log_line() {
    let mut pool = Pool::new(config("a", 7), src(&[None]).map(|b| b as _), None, T);
    let mut f = mark("f", 0, 0, None);
    f.cores = Some(5.5);
    let mut held = mark("g", 1, 1, None);
    held.cores = Some(0.0);
    held.background = Some(1);
    let s = take(
        &mut pool,
        ask(4, 1, Kind::Backlog),
        &[f.clone(), held.clone()],
        7,
        T,
    );
    assert_eq!(s.grant, 1);
    let r = take(
        &mut pool,
        ask(2, 1, Kind::Backlog),
        &[f, held],
        7,
        T + 1_000,
    );
    assert_eq!(
        (r.grant, pool.refusal(), r.log),
        (0, Some(Refusal::Ceiling), None)
    );
}

#[test]
fn a_tree_and_host_log_one_line_per_episode() {
    let tree = src(&[None, Some(0.5), Some(0.5), Some(0.5)]);
    let host = src(&[None, Some(7.5), Some(3.0), Some(3.0)]);
    let mut pool = Pool::new(
        config("a", 7),
        tree.map(|b| b as _),
        host.map(|b| b as _),
        T,
    );
    let mut f = mark("f", 2, 2, None);
    f.cores = Some(2.0);
    f.background = Some(2);
    let first = take(
        &mut pool,
        ask(3, 1, Kind::Backlog),
        &[f.clone()],
        7,
        T + 1_000,
    );
    assert_eq!(first.grant, 0);
    let line =
        "the background ceiling refused a backlog tier: 7 busy CPUs, ceiling 6 (0.75 of 8 CPUs)";
    assert_eq!(first.log.as_deref(), Some(line));
    let quiet = take(
        &mut pool,
        ask(3, 1, Kind::Backlog),
        &[f.clone()],
        7,
        T + 1_500,
    );
    assert_eq!((quiet.grant, quiet.log), (0, None));
    let ends = take(&mut pool, ask(3, 1, Kind::Backlog), &[f], 7, T + 3_000);
    assert_eq!(ends.grant, 3);
    let end = "the background ceiling let a backlog tier start after 2 s and 2 refused looks";
    assert_eq!(ends.log.as_deref(), Some(end));
}

#[test]
fn the_floor_serves_the_oldest_waiter_its_fewest_then_rotates() {
    let busy = || src(&[Some(0.0); 20]).map(|b| b as Box<dyn TreeCpu + Send>);
    let host = || src(&[Some(9.0); 20]).map(|b| b as Box<dyn HostCpu + Send>);
    let mut a = Pool::new(config("a", 7), busy(), host(), T);
    let mut b = Pool::new(config("b", 7), busy(), host(), T);
    let fa = take(&mut a, ask(2, 1, Kind::Backlog), &[], 7, T + 1_000);
    assert_eq!((fa.grant, fa.mark.since), (1, None), "the floor served a");
    let rb = take(
        &mut b,
        ask(2, 1, Kind::Backlog),
        std::slice::from_ref(&fa.mark),
        6,
        T + 1_000,
    );
    assert_eq!((rb.grant, rb.mark.since), (0, Some(T + 1_000)));
    let ra = take(
        &mut a,
        ask(2, 1, Kind::Backlog),
        std::slice::from_ref(&rb.mark),
        6,
        T + 2_000,
    );
    assert_eq!(ra.grant, 0, "a's own background tier blocks a second floor");
    // TS clears the mark when the last lease ends, though a still waits.
    assert_eq!(a.release(fa.lease.unwrap(), T + 3_000), Some(Update::Clear));
    let fb = take(&mut b, ask(2, 1, Kind::Backlog), &[], 7, T + 3_000);
    assert_eq!(fb.grant, 1, "the older waiter b gets the floor");
    let behind = take(&mut a, ask(2, 1, Kind::Backlog), &[fb.mark], 6, T + 3_000);
    assert_eq!(behind.grant, 0);
}

#[test]
fn split_tree_samples_charge_a_clone_once() {
    // Start, activation and refresh each read the tree: the refresh measures.
    let mut a = Pool::new(
        config("a", 7),
        src(&[None, None, Some(2.0)]).map(|b| b as _),
        None,
        T,
    );
    let mut b = Pool::new(
        config("b", 7),
        src(&[None, None, Some(2.0)]).map(|b| b as _),
        None,
        T,
    );
    a.running(3, T).unwrap();
    b.running(3, T).unwrap();
    let Some(Update::Write(ma)) = a.refresh(T + 10_000) else {
        panic!()
    };
    let Some(Update::Write(mb)) = b.refresh(T + 10_000) else {
        panic!()
    };
    assert_eq!(ma.cores.unwrap() + mb.cores.unwrap(), 4.0);
    let s = take(&mut b, ask(4, 1, Kind::Backlog), &[ma], 7, T + 11_000);
    assert_eq!(
        b.gate().unwrap().busy_cores,
        Some(4.0),
        "b counts a's two and its own two"
    );
    assert_eq!(s.grant, 2, "ceiling 6 minus the clone's 4");
}
