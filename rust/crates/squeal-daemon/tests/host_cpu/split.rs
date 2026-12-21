//! The split alone: one source, readers per share, injected weights.

use squeal_daemon::host_pool::cpu::{CloneSplit, SAMPLE_GAP_MS};

use crate::common::*;

#[test]
fn no_source_gives_no_readers_and_never_samples() {
    let mono = Mono::default();
    let mut split = CloneSplit::new(None, mono.clock());
    let r = split.readers();
    assert!(r.tree.is_none() && r.host.is_none());
    assert!(!r.share.live() && !split.has_tree());
    mono.advance(5_000.0);
    assert!(!split.sample());
    assert_eq!(split.samples(), 0);
}

#[test]
fn a_tree_without_a_host_gives_no_host_reader() {
    let (_rig, mut split) = Rig::new(4.0, None);
    let r = split.readers();
    assert!(r.tree.is_some() && r.host.is_none() && r.share.live());
}

#[test]
fn equal_weights_split_four_cores_two_and_two_and_the_host_whole() {
    let (rig, mut split) = Rig::new(4.0, Some(6.0));
    let mut a = split.readers();
    let mut b = split.readers();
    let (ta, tb) = (a.tree.as_mut().unwrap(), b.tree.as_mut().unwrap());
    let (ha, hb) = (a.host.as_mut().unwrap(), b.host.as_mut().unwrap());
    assert_eq!(
        (ta.read(), tb.read(), ha.read(), hb.read()),
        (None, None, None, None)
    );
    split.weigh(&a.share, 2);
    split.weigh(&b.share, 2);
    rig.step(&mut split, 1_000.0);
    rig.step(&mut split, 1_000.0);
    let (ca, cb) = (ta.read(), tb.read());
    assert!(near(ca, 2.0) && near(cb, 2.0), "{ca:?} {cb:?}");
    // The host is never split: each root sees all of it.
    assert!(near(ha.read(), 6.0) && near(hb.read(), 6.0));
}

#[test]
fn a_window_without_workers_or_data_is_none_not_a_measured_zero() {
    let (rig, mut split) = Rig::new(4.0, None);
    let mut a = split.readers();
    let mut b = split.readers();
    let (ta, tb) = (a.tree.as_mut().unwrap(), b.tree.as_mut().unwrap());
    // The first window is empty.
    assert_eq!(ta.read(), None);
    assert_eq!(tb.read(), None);
    split.weigh(&a.share, 1);
    rig.step(&mut split, 2_000.0);
    rig.step(&mut split, 2_000.0);
    // B had no workers: no measurement, so its pool keeps its estimate.
    assert_eq!(tb.read(), None);
    assert!(near(ta.read(), 4.0));
    // No sample since the last read: an empty window.
    assert_eq!(ta.read(), None);
}

#[test]
fn a_failed_read_breaks_the_window_and_two_good_samples_recover() {
    let (rig, mut split) = Rig::new(4.0, Some(5.0));
    let mut a = split.readers();
    let (t, h) = (a.tree.as_mut().unwrap(), a.host.as_mut().unwrap());
    split.weigh(&a.share, 3);
    rig.step(&mut split, 1_000.0);
    t.read();
    h.read();
    rig.set(None, None);
    rig.step(&mut split, 1_000.0);
    rig.set(Some(4.0), Some(5.0));
    rig.step(&mut split, 1_000.0);
    // The window spans the failure.
    assert_eq!((t.read(), h.read()), (None, None));
    rig.step(&mut split, 1_000.0);
    assert!(near(t.read(), 4.0) && near(h.read(), 5.0));
}

#[test]
fn staggered_readers_across_a_weight_change_each_read_their_own_window() {
    let (rig, mut split) = Rig::new(4.0, None);
    let mut a = split.readers();
    let mut b = split.readers();
    let (ta, tb) = (a.tree.as_mut().unwrap(), b.tree.as_mut().unwrap());
    split.weigh(&a.share, 1);
    split.weigh(&b.share, 3);
    rig.step(&mut split, 1_000.0);
    ta.read();
    tb.read();
    rig.step(&mut split, 1_000.0);
    assert!(near(ta.read(), 1.0));
    split.weigh(&a.share, 3);
    split.weigh(&b.share, 1);
    rig.step(&mut split, 1_000.0);
    assert!(near(ta.read(), 3.0));
    // B's window held both weightings: 3 then 1 core.
    assert!(near(tb.read(), 2.0));
}

#[test]
fn a_weight_change_inside_one_sample_window_is_charged_by_time() {
    let (rig, mut split) = Rig::new(4.0, None);
    let mut a = split.readers();
    let mut b = split.readers();
    let (ta, tb) = (a.tree.as_mut().unwrap(), b.tree.as_mut().unwrap());
    split.weigh(&b.share, 2);
    rig.step(&mut split, 1_000.0);
    ta.read();
    tb.read();
    // B alone for 1 s (4 cores), then A joins at 2:2 for 1 s, one sample.
    rig.mono.advance(1_000.0);
    split.weigh(&a.share, 2);
    rig.step(&mut split, 1_000.0);
    // A had workers 1 s of the 2 s window, at half the clone.
    assert!(near(ta.read(), 2.0));
    assert!(near(tb.read(), 3.0));
}

#[test]
fn one_roots_reset_keeps_the_others_history() {
    let (rig, mut split) = Rig::new(4.0, None);
    let mut a = split.readers();
    let mut b = split.readers();
    let (ta, tb) = (a.tree.as_mut().unwrap(), b.tree.as_mut().unwrap());
    split.weigh(&b.share, 2);
    rig.step(&mut split, 1_000.0);
    tb.read();
    rig.step(&mut split, 1_000.0);
    // A activates: its reset and read start its own window only.
    split.weigh(&a.share, 2);
    ta.reset();
    assert_eq!(ta.read(), None);
    rig.step(&mut split, 1_000.0);
    assert!(near(ta.read(), 2.0));
    // B: 4 cores alone for 1 s, then 2 for 1 s.
    assert!(near(tb.read(), 3.0));
}

#[test]
fn a_root_weighed_down_keeps_its_part_and_a_last_reader_retiring_charges_nobody() {
    let (rig, mut split) = Rig::new(4.0, None);
    let a = split.readers();
    let mut b = split.readers();
    split.weigh(&a.share, 2);
    split.weigh(&b.share, 2);
    let tb = b.tree.as_mut().unwrap();
    rig.step(&mut split, 1_000.0);
    tb.read();
    // A's tiers end, then its pool closes mid-window.
    rig.mono.advance(500.0);
    split.weigh(&a.share, 0);
    drop(a.tree);
    drop(a.host);
    assert!(!a.share.live());
    split.weigh(&a.share, 5);
    rig.step(&mut split, 500.0);
    // B: half the clone while A ran, all of it after.
    assert!(near(tb.read(), 3.0));
    // The last reader retires mid-window, not weighed down.
    rig.mono.advance(500.0);
    drop(b);
    rig.step(&mut split, 500.0);
    let mut c = split.readers();
    let tc = c.tree.as_mut().unwrap();
    assert_eq!(tc.read(), None);
    split.weigh(&c.share, 1);
    rig.step(&mut split, 1_000.0);
    assert!(near(tc.read(), 4.0));
}

#[test]
fn a_root_retired_without_weighing_down_is_charged_to_the_survivor() {
    let (rig, mut split) = Rig::new(4.0, None);
    let a = split.readers();
    let mut b = split.readers();
    split.weigh(&a.share, 2);
    split.weigh(&b.share, 2);
    let tb = b.tree.as_mut().unwrap();
    rig.step(&mut split, 1_000.0);
    tb.read();
    rig.mono.advance(500.0);
    drop(a);
    rig.step(&mut split, 500.0);
    // A's last half second counts as B's: more CPU, never less.
    assert!(near(tb.read(), 4.0));
}

#[test]
fn a_sample_older_than_30_s_reads_none() {
    let (rig, mut split) = Rig::new(4.0, Some(4.0));
    let mut a = split.readers();
    let (t, h) = (a.tree.as_mut().unwrap(), a.host.as_mut().unwrap());
    split.weigh(&a.share, 2);
    rig.step(&mut split, 1_000.0);
    t.read();
    h.read();
    rig.step(&mut split, 1_000.0);
    // Nobody sampled for 30 s: the last window is not a current reading.
    rig.mono.advance(30_000.0);
    assert_eq!((t.read(), h.read()), (None, None));
    // The window is not consumed: the next sample answers it whole.
    rig.step(&mut split, 0.0);
    assert!(near(t.read(), 4.0) && near(h.read(), 4.0));
}

#[test]
fn simultaneous_and_polled_reads_take_one_sample_per_gap() {
    let (rig, mut split) = Rig::new(4.0, Some(4.0));
    let mut readers: Vec<_> = (0..5).map(|_| split.readers()).collect();
    for r in &readers {
        split.weigh(&r.share, 1);
    }
    let base = split.samples();
    rig.mono.advance(1_000.0);
    // A round: every root samples, looks and refreshes at once.
    for r in &mut readers {
        split.sample();
        r.tree.as_mut().unwrap().read();
        r.host.as_mut().unwrap().read();
        split.sample();
    }
    assert_eq!(split.samples(), base + 1);
    // An owner polling every 25 ms for 2 s.
    for _ in 0..80 {
        rig.mono.advance(25.0);
        split.sample();
    }
    let polled = split.samples() - base - 1;
    assert!(polled as f64 <= 2_000.0 / SAMPLE_GAP_MS, "{polled}");
    // Reads alone never sample.
    let before = split.samples();
    rig.mono.advance(5_000.0);
    for r in &mut readers {
        r.tree.as_mut().unwrap().read();
    }
    assert_eq!(split.samples(), before);
}
