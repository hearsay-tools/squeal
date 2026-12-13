use super::*;
use squeal_hooks::Event;

fn fast(harness: Harness, active: bool, wait_ms: f64) -> Fast {
    let Entry::Fast(fast) = enter(
        harness,
        &Event::Stop {
            active,
            guarded: false,
        },
        true,
        0,
        1_000,
        wait_ms,
    ) else {
        panic!()
    };
    fast
}

fn open() -> Required<'static> {
    Required {
        tests: &["e2e"],
        open_tests: &["e2e"],
        group_texts: true,
        ..Required::default()
    }
}

#[test]
fn first_hold_allows_record_before_news_without_a_reservation() {
    for news in [false, true] {
        let mut f = fast(Harness::Codex, false, 0.0);
        let view = View::default();
        let mut read = FastRead::default();
        assert_eq!(
            f.poll(1000, &view, &open(), &read),
            FastAction::Pending(Pending {
                by_ms: 1500,
                retry_ms: 25
            })
        );
        read.recorded = true;
        assert_eq!(
            f.poll(1150, &view, &open(), &read),
            FastAction::PrepareNews { register: false }
        );
        read.news = news;
        match f.poll(1150, &view, &open(), &read) {
            FastAction::End(end) => {
                assert!(!news && end.handoff);
                assert_eq!(end.at_revision, Some(0));
            }
            FastAction::Speak(report) => {
                assert!(news && report.news && report.reasons.is_empty() && !report.count_hold)
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn no_record_by_500_counts_one_even_on_quiet_continuation_but_not_past_max() {
    let mut f = fast(Harness::Codex, true, 5000.0);
    let read = FastRead {
        fast_pending: true,
        news: true,
        block_known: true,
        current_failure: true,
        ..Default::default()
    };
    let mut v = View::default();
    assert!(!f.ensure_if_stale());
    assert!(matches!(
        f.poll(1499, &v, &open(), &read),
        FastAction::Pending(Pending { retry_ms: 1, .. })
    ));
    let FastAction::Speak(report) = f.poll(1500, &v, &open(), &read) else {
        panic!()
    };
    assert!(report.count_hold && !report.news);
    assert!(matches!(
        report.reasons.as_slice(),
        [Reason::Required(Hold { last: true, .. })]
    ));
    v.holds = 1;
    let mut again = fast(Harness::Codex, true, 5000.0);
    assert!(matches!(
        again.poll(1000, &v, &open(), &read),
        FastAction::End(End {
            at_revision: None,
            ..
        })
    ));
    let two = Required {
        max_holds: 2,
        ..open()
    };
    let mut second = fast(Harness::Codex, true, 5000.0);
    assert!(matches!(
        second.poll(1000, &v, &two, &read),
        FastAction::Speak(_)
    ));
}

#[test]
fn two_entries_need_the_same_registration_harness_and_version() {
    use squeal_hooks::Generation;
    let a = Generation("a".into());
    let b = Generation("b".into());
    let record = Record {
        generation: &a,
        registered_ms: 7,
        harness: Harness::Codex,
        version: "1",
    };
    assert!(record.matches(&record)); // compact
    assert!(!record.matches(&Record {
        generation: &b,
        ..record
    })); // same-ms resume
    assert!(!record.matches(&Record {
        harness: Harness::ClaudeCode,
        ..record
    }));
    assert!(!record.matches(&Record {
        version: "2",
        ..record
    }));
    assert!(!record.matches(&Record {
        registered_ms: 8,
        ..record
    }));
}

#[test]
fn guarded_end_rechecks_even_on_third_attempt_and_never_ends_unchecked() {
    for recorded in [true, false] {
        let mut f = fast(Harness::ClaudeCode, false, 0.0);
        let read = FastRead {
            recorded,
            ..Default::default()
        };
        let r = Required {
            open_tests: &[],
            ..open()
        };
        let mut v = View::default();
        assert!(matches!(
            f.poll(1000, &v, &r, &read),
            FastAction::PrepareNews { .. }
        ));
        for revision in 1..=3 {
            v.revision = revision;
            let FastAction::End(end) = f.poll(1010, &v, &r, &read) else {
                panic!()
            };
            assert_eq!(end.at_revision, Some(revision));
            assert!(end.handoff);
            let moved = end.moved();
            if revision < 3 {
                assert_eq!(moved, None);
                continue;
            }
            let block = moved.unwrap();
            assert_eq!(block.reasons, [Reason::RevisionChangedThrice]);
            assert_eq!(block.count_hold, !recorded);
            assert_eq!(block.revision, 3);
        }
        assert_eq!(f.poll(1100, &v, &r, &read), FastAction::Cancelled);
    }
}

#[test]
fn fast_wait_excludes_lanes_stops_for_holds_and_overlaps_record_budget() {
    let v = View {
        endpoint: true,
        ..Default::default()
    };
    for held in [true, false] {
        let mut f = fast(Harness::ClaudeCode, false, 3000.0);
        let read = FastRead {
            worktree_held: held,
            fast_pending: true,
            lane_pending: true,
            ..Default::default()
        };
        if !held {
            assert_eq!(
                f.poll(2498, &v, &open(), &read),
                FastAction::Pending(Pending {
                    by_ms: 2500,
                    retry_ms: 2
                })
            );
        }
        let now = if held { 1000 } else { 2500 };
        let r = Required::default();
        assert!(matches!(
            f.poll(now, &v, &r, &read),
            FastAction::PrepareNews { .. }
        ));
        assert!(matches!(
            f.poll(now, &v, &r, &read),
            FastAction::End(End {
                nudge: true,
                handoff: false,
                ..
            })
        ));
    }
    let mut f = fast(Harness::Antigravity, false, 1000.0);
    let read = FastRead {
        lane_pending: true,
        ..Default::default()
    };
    assert!(matches!(
        f.poll(1000, &v, &open(), &read),
        FastAction::PrepareNews { .. }
    ));
    assert!(matches!(
        f.poll(1000, &v, &open(), &read),
        FastAction::End(End { handoff: true, .. })
    ));
    assert_eq!(f.poll(3000, &v, &open(), &read), FastAction::Cancelled);
}

#[path = "traits.rs"]
mod traits;
