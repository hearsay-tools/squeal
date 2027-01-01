use super::*;

#[test]
fn images_of_several_worktrees_are_bounded_by_checks_and_age() {
    let (_tmp, _s, _writers, mut db, pin, _) = crate::test_news::parity::fixture();
    let tx = db.transaction().unwrap();
    let images = Images::default();
    for (wt, checks) in [("a", 3), ("b", 9), ("c", 2)] {
        let base = Base::sized(&tx, &pin, checks).unwrap();
        images.keep(wt, 1, &Arc::new(base));
    }
    let left = |most| {
        let mut lines = images.0.lock().unwrap();
        Images::bound(&mut lines, most);
        let mut left: Vec<_> = (lines.iter().filter(|(_, l)| l.image.is_some()))
            .map(|(wt, _)| wt.to_string())
            .collect();
        left.sort();
        left.concat()
    };
    assert_eq!(left(14), "abc");
    // The oldest read goes first. One alone may be of any size.
    assert_eq!(left(13), "bc");
    assert!(images.seed("b", 1).is_some());
    assert_eq!(left(1), "b");
    let mut lines = images.0.lock().unwrap();
    lines.get_mut("b").unwrap().image.as_mut().unwrap().read = Some(Instant::now() - UNREAD);
    drop(lines);
    assert_eq!(left(14), "");
    assert!(!images.warm());
}

/// Five agents at work held 350 MB (032-1245).
#[test]
fn an_image_that_cannot_stay_goes_before_the_next_whole_read() {
    let (_tmp, _s, _writers, mut db, pin, _) = crate::test_news::parity::fixture();
    let tx = db.transaction().unwrap();
    let images = Images::default();
    let keep = |wt: &str, commit, checks| {
        images.keep(
            wt,
            commit,
            &Arc::new(Base::sized(&tx, &pin, checks).unwrap()),
        );
    };
    let left = || {
        let lines = images.0.lock().unwrap();
        let mut left: Vec<_> = (lines.iter().filter(|(_, l)| l.image.is_some()))
            .map(|(wt, _)| wt.to_string())
            .collect();
        left.sort();
        left.concat()
    };
    let size = TOGETHER / 2 - 1;
    images.room("a", size);
    keep("a", 1, size);
    images.room("b", size);
    assert_eq!(left(), "a");
    keep("b", 1, size);
    assert!(images.seed("a", 1).is_some());
    images.room("c", size);
    assert_eq!(left(), "a", "the oldest read goes, and before the decode");
    keep("c", 1, size);
    assert_eq!(left(), "ac");
    // An older read of one that has a newer image.
    images.room("c", size);
    assert_eq!(left(), "ac");
    // One that a commit ended, and a small one fits.
    images.end(&"a".into(), 2);
    images.room("a", size);
    assert_eq!(left(), "c");
    keep("a", 2, size);
    keep("s", 1, 1);
    assert_eq!(left(), "acs");
    images.end(&"s".into(), 2);
    images.room("s", 1);
    assert_eq!(left(), "ac");
    // A larger one has its image, and alone.
    keep("d", 1, TOGETHER + 1);
    assert_eq!(left(), "d");
    images.end(&"d".into(), 2);
    keep("a", 3, size);
    images.room("d", TOGETHER + 1);
    assert_eq!(left(), "");
}

/// The hooks of five agents that only read each decoded all checks again, and
/// took the room from the worktree whose hook came next (032-1245).
#[test]
fn a_decode_ahead_of_a_stop_takes_no_room_from_an_agent_at_work() {
    let (_tmp, _s, _writers, mut db, pin, _) = crate::test_news::parity::fixture();
    let tx = db.transaction().unwrap();
    let images = Images::default();
    let sized = |checks| Arc::new(Base::sized(&tx, &pin, checks).unwrap());
    let size = TOGETHER / 2 - 1;
    let decoding = images.begin("a", 1).unwrap();
    assert!(images.fits("a") && images.fits("b"), "not counted yet");
    assert!(images.admit("a", size) && !images.admit("b", size + 3));
    assert!(!images.missing("b", false), "its size is known now");
    images.keep("a", 1, &sized(size));
    drop(decoding);
    // One that is on its way counts too.
    let decoding = images.begin("b", 1).unwrap();
    assert!(images.admit("b", size) && !images.missing("b", false));
    assert!(!images.admit("c", size) && !images.missing("c", false));
    assert!(images.missing("c", true), "the counts have room");
    images.keep("b", 1, &sized(size));
    drop(decoding);
    assert!(!images.missing("a", false) && !images.missing("b", false));
    assert!(!images.missing("c", false));
    // The Stop of the third decodes, and the one read least recently goes.
    images.used(&Key::new("a", "s", "main").unwrap());
    images.room("c", size);
    images.keep("c", 1, &sized(size));
    assert!(!images.missing("b", false), "not at the next tool call");
    // `c` had its Stop. A minute later its room is free for one at work.
    images.older();
    images.used(&Key::new("a", "s", "main").unwrap());
    assert!(images.missing("b", false) && images.fits("b"));
    images.room("b", size);
    images.keep("b", 1, &sized(size));
    assert!(images.seed("a", 1).is_some() && images.seed("c", 1).is_none());
    // One larger than all may be: alone, not beside one that is read.
    images.keep("d", 1, &sized(TOGETHER + 1));
    images.end(&"d".into(), 2);
    assert!(images.missing("d", false));
    images.keep("s", 1, &sized(1));
    assert!(!images.missing("d", false));
}

#[test]
fn an_image_that_does_not_fit_twice_in_a_row_is_dropped() {
    let (_tmp, _s, _writers, mut db, pin, _) = crate::test_news::parity::fixture();
    let tx = db.transaction().unwrap();
    let images = Images::default();
    images.keep("w", 1, &Arc::new(Base::sized(&tx, &pin, 1).unwrap()));
    for (fits, kept) in [(false, true), (true, true), (false, true), (false, false)] {
        images.fitted("w", fits);
        assert_eq!(images.seed("w", 1).is_some(), kept);
    }
}

#[test]
fn a_read_takes_the_decode_that_runs_and_not_a_worthless_one() {
    let (_tmp, _s, _writers, mut db, pin, _) = crate::test_news::parity::fixture();
    let base = Arc::new(Base::sized(&db.transaction().unwrap(), &pin, 1).unwrap());
    // Kept, ended by a commit of the same files, failed, and a panic.
    for case in 0..4 {
        let images = Images::default();
        let decoding = images.begin("w", 5).unwrap();
        assert!(images.begin("w", 6).is_none(), "one at a time");
        assert!(images.seed("w", 4).is_none(), "of an older snapshot");
        std::thread::scope(|scope| {
            let read = scope.spawn(|| images.seed("w", 7).is_some());
            let end = Instant::now() + Duration::from_millis(50);
            while Instant::now() < end {
                assert!(!read.is_finished(), "it did not wait");
                std::thread::yield_now();
            }
            match case {
                0 => images.keep("w", 5, &base),
                1 => images.end(&"w".into(), 6),
                _ => {}
            }
            if case == 1 {
                assert!(!read.join().unwrap(), "it goes on at once");
                images.keep("w", 5, &base);
                assert!(images.missing("w", false));
                drop(decoding);
            } else {
                let end = scope.spawn(move || {
                    let _decoding = decoding;
                    assert!(case != 3, "on purpose");
                });
                assert_eq!(end.join().is_err(), case == 3);
                assert_eq!(read.join().unwrap(), case == 0);
            }
        });
        assert_eq!(images.missing("w", false), case != 0);
    }
}

/// A read keeps what it read when it ends, also after a newer read kept its
/// own. What was touched between the two is no longer known then.
#[test]
fn nothing_is_kept_of_a_snapshot_whose_later_commits_are_forgotten() {
    let (_tmp, _s, _writers, mut db, pin, _) = crate::test_news::parity::fixture();
    let base = Arc::new(Base::sized(&db.transaction().unwrap(), &pin, 1).unwrap());
    let wt: Arc<str> = "w".into();
    let touched = || {
        let images = Images::default();
        images.touch(&wt, 2, vec![TestFileRef::new("p", "x.js")], None);
        images
    };
    let images = touched();
    images.keep("w", 3, &base);
    images.keep_counts("w", 1, Arc::default());
    assert!(images.counts("w", 3).is_none());
    let images = touched();
    images.keep_counts("w", 3, Arc::default());
    images.keep("w", 1, &base);
    assert!(images.seed("w", 3).is_none());
    // Each needs the commits after its own.
    let images = touched();
    images.keep("w", 1, &base);
    images.keep_counts("w", 3, Arc::default());
    assert_eq!(images.seed("w", 3).unwrap().dirty.len(), 1);
    assert_eq!(images.counts("w", 3).unwrap().1.len(), 0);
    // An image that was dropped leaves no revisions for an older one.
    let images = Images::default();
    images.keep_counts("w", 1, Arc::default());
    images.touch(&wt, 3, vec![], Some(7));
    images.keep("w", 4, &base);
    images.fitted("w", false);
    images.fitted("w", false);
    images.keep("w", 2, &base);
    assert!(images.seed("w", 4).is_none());
}

/// The clean-up of a quiet writer would drop what the decode is about to keep.
#[test]
fn a_decode_that_runs_is_waited_for_like_an_image() {
    let images = Images::default();
    let decoding = images.begin("w", 1).unwrap();
    assert!(images.warm());
    drop(decoding);
    assert!(!images.warm(), "it failed");
}
