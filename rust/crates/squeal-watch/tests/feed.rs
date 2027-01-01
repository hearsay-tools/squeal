use squeal_watch::{Batch, Feed, Loss, WatchSpec};
use std::path::{Path, PathBuf};

#[test]
fn a_storm_cannot_extend_the_first_deadline_or_overflow_silently() {
    let mut feed = Feed::new(0, WatchSpec::default()).unwrap();
    assert!(feed.drain(0).unwrap().reconcile);
    for t in (0..500).step_by(50) {
        feed.hint(t, Path::new("src/input"));
        assert!(feed.drain(t).is_none());
    }
    assert_eq!(feed.next_wake(), 500);
    assert_eq!(feed.drain(500).unwrap().paths, [PathBuf::from("src/input")]);
    for n in 0..10_000 {
        feed.hint(501, Path::new(&format!("src/{n}")));
    }
    let batch = feed.drain(501).unwrap();
    assert!(batch.reconcile && batch.lost.is_some());
    assert!(batch.paths.len() < 10_000);
}

#[test]
fn quiet_dedup_byte_names_and_periodic_pass_even_under_load() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let mut feed = Feed::new(1, WatchSpec::default()).unwrap();
    feed.drain(1).unwrap();
    let raw = Path::new(OsStr::from_bytes(b"src/\xff"));
    feed.hint(2, raw);
    feed.hint(101, raw);
    assert!(feed.drain(200).is_none());
    assert_eq!(feed.next_wake(), 201);
    let batch = feed.drain(201).unwrap();
    assert!(!batch.reconcile && batch.lost.is_none());
    assert_eq!(batch.paths, [raw]);
    assert_eq!(feed.next_wake(), 30_001);
    feed.hint(30_000, raw);
    assert!(feed.drain(30_001).unwrap().reconcile);
    assert!(feed.drain(30_002).is_none());
}

#[test]
fn temp_release_is_once_and_only_new_existing_files_wait() {
    let mut feed = Feed::new(0, WatchSpec::default()).unwrap();
    feed.drain(0).unwrap();
    let temp = Path::new("dir/file.tmp.123.aB4");
    for normal in [
        "src/real",
        "a.tmp.1.",
        "a.tmp.1.$",
        "a.tmp.a.1",
        "a.tmp.1.a/name",
    ] {
        assert!(!feed.hold_temp(10, Path::new(normal), true, false));
    }
    assert!(!feed.hold_temp(10, temp, true, true));
    assert!(feed.hold_temp(11, temp, true, false));
    assert!(!feed.hold_temp(12, temp, false, false));
    assert!(feed.hold_temp(15, temp, true, false));
    assert!(feed.hold_temp(250, temp, true, false));
    assert_eq!(feed.next_wake(), 5015);
    assert!(feed.drain(5014).is_none());
    assert_eq!(feed.drain(5015).unwrap().paths, [temp]);
    assert!(!feed.hold_temp(5015, temp, true, false));
    assert!(feed.drain(5016).is_none());
}

#[test]
fn paths_are_relative_and_exclusions_are_component_aware() {
    let mut spec = WatchSpec::default();
    spec.excluded.insert("out".into());
    spec.extra_files.insert("out/important".into());
    let mut feed = Feed::new(0, spec).unwrap();
    feed.drain(0).unwrap();
    for p in [".git/store", "out", "out/gen", "out/important", "outside"] {
        feed.hint(0, p.as_ref());
    }
    assert_eq!(
        feed.drain(100).unwrap().paths,
        [Path::new("out/important"), Path::new("outside")]
    );
    for p in ["", "/tmp", "x/../y"] {
        feed.hint(101, p.as_ref());
        let batch = feed.drain(101).unwrap();
        assert!(batch.reconcile && batch.lost.is_some() && batch.paths.is_empty());
    }
    for p in ["nested/.git", "dir/.gitignore"] {
        feed.hint(102, p.as_ref());
        assert!(feed.drain(202).unwrap().reconcile);
    }
}

#[test]
fn loss_is_latched_and_an_unsuccessful_pass_can_be_requested_again() {
    use squeal_watch::Loss;
    let mut feed = Feed::new(0, WatchSpec::default()).unwrap();
    feed.drain(0).unwrap();
    feed.hint(10, Path::new("edit"));
    feed.report_loss(Loss::Dropped);
    feed.report_loss(Loss::Watch(std::io::Error::other("watch limit")));
    let batch = feed.drain(11).unwrap();
    assert!(matches!(batch.lost, Some(Loss::Dropped)) && batch.reconcile);
    assert!(feed.drain(11).is_none());
    feed.request_reconcile();
    let retry = feed.drain(12).unwrap();
    assert!(retry.reconcile && retry.lost.is_none());
    feed.report_loss(Loss::Watch(std::io::Error::other("watch limit")));
    assert!(matches!(feed.drain(12).unwrap().lost, Some(Loss::Watch(_))));
}

#[test]
fn temp_release_does_not_flush_an_unrelated_burst_early() {
    let mut feed = Feed::new(0, WatchSpec::default()).unwrap();
    feed.drain(0).unwrap();
    let temp = Path::new("a.tmp.1.a");
    assert!(feed.hold_temp(1, temp, true, false));
    feed.hint(5000, Path::new("unrelated"));
    assert_eq!(feed.drain(5001).unwrap().paths, [temp]);
    assert_eq!(feed.next_wake(), 5100);
    assert_eq!(feed.drain(5100).unwrap().paths, [Path::new("unrelated")]);
}

#[test]
fn a_prepopulated_ignored_tree_can_bring_an_extra_input_into_scope() {
    let mut spec = WatchSpec::default();
    spec.excluded.insert("logs".into());
    spec.extra_files.insert("logs/sub/input".into());
    let mut feed = Feed::new(0, spec).unwrap();
    feed.drain(0).unwrap();
    feed.hint(1, Path::new("logs/sub"));
    let batch = feed.drain(1).unwrap();
    assert!(batch.reconcile && batch.paths.is_empty());
}

#[test]
fn exceeding_temp_capacity_does_not_schedule_a_tight_full_pass_loop() {
    let mut feed = Feed::new(0, WatchSpec::default()).unwrap();
    feed.drain(0).unwrap();
    for i in 0..5000 {
        feed.hold_temp(1, Path::new(&format!("a.tmp.{i}.a")), true, false);
    }
    let full = feed.drain(1).unwrap();
    assert!(full.reconcile && full.lost.is_some());
    assert!(!feed.hold_temp(2, Path::new("a.tmp.4999.a"), true, false));
    assert!(feed.drain(2).is_none());
    assert!(feed.drain(5001).unwrap().paths.len() < 5000);
}

#[test]
fn two_batches_in_one_keep_all_that_either_says() {
    let batch = |paths: &[&str], reconcile, lost| Batch {
        paths: paths.iter().map(PathBuf::from).collect(),
        reconcile,
        lost,
    };
    let both = batch(&["b", "c"], false, None).and(batch(&["a", "b"], false, None));
    assert_eq!(both.paths, ["a", "b", "c"].map(PathBuf::from));
    assert!(!both.reconcile && both.lost.is_none());
    for (one, two) in [(true, false), (false, true)] {
        let loss = |lost: bool| lost.then_some(Loss::Dropped);
        let both = batch(&[], one, loss(one)).and(batch(&[], two, loss(two)));
        assert!(both.reconcile && matches!(both.lost, Some(Loss::Dropped)));
    }
}

/// 032-1401. What a narrow look answers, and what needs one at everything.
#[test]
fn only_names_are_neither_a_loss_nor_a_look_at_everything() {
    let batch = |feed: &mut Feed| feed.drain(1_000).unwrap().only_names();
    let fresh = || {
        let mut feed = Feed::new(0, WatchSpec::default()).unwrap();
        feed.drain(0).unwrap();
        feed
    };
    let mut feed = fresh();
    feed.hint(500, Path::new("src/a"));
    assert!(batch(&mut feed));
    for rules in [".git", "src/.gitignore"] {
        let mut feed = fresh();
        feed.hint(500, Path::new("src/a"));
        feed.hint(500, Path::new(rules));
        assert!(!batch(&mut feed), "{rules}");
    }
    let mut feed = fresh();
    feed.hint(500, Path::new("src/a"));
    feed.report_loss(Loss::Dropped);
    assert!(!batch(&mut feed));
    let mut feed = fresh();
    feed.look_after_run();
    assert!(!batch(&mut feed));
}
