//! The real `/proc` source of this process under the split.

use squeal_daemon::host_pool::cpu::ProcClone;

#[cfg(target_os = "linux")]
#[test]
fn this_process_is_one_tree_beside_the_host_and_reads_a_finite_share() {
    use squeal_daemon::host_pool::cpu::{CloneSplit, SAMPLE_GAP_MS};
    use std::time::{Duration, Instant};

    let source = ProcClone::this_process().expect("a Linux /proc tree");
    let start = Instant::now();
    let mut split = CloneSplit::new(
        Some(Box::new(source)),
        Box::new(move || start.elapsed().as_secs_f64() * 1000.0),
    );
    assert!(split.has_tree() && split.has_host());
    let mut r = split.readers();
    split.weigh(&r.share, 1);
    let (tree, host) = (r.tree.as_mut().unwrap(), r.host.as_mut().unwrap());
    assert_eq!((tree.read(), host.read()), (None, None));
    let gap = Duration::from_millis(SAMPLE_GAP_MS as u64 + 100);
    for _ in 0..2 {
        std::thread::sleep(gap);
        assert!(split.sample());
    }
    let (t, h) = (tree.read().unwrap(), host.read().unwrap());
    assert!(t.is_finite() && t >= 0.0, "{t}");
    assert!(h.is_finite() && h >= 0.0, "{h}");
    assert_eq!(split.samples(), 3);
}

#[cfg(not(target_os = "linux"))]
#[test]
fn without_proc_there_is_no_tree() {
    assert!(ProcClone::this_process().is_none());
}
