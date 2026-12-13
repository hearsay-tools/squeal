use super::*;
use squeal_json::JsString;

#[test]
fn one_empty_trim_cannot_swallow_a_failure_committed_after_it() {
    let (a, b, k) = (
        JsString::from("p\0a"),
        JsString::from("p\0b"),
        JsString::from("K"),
    );
    let pending = File {
        key: Some(Some(&k)),
        queued: true,
        ..File::default()
    };
    let mut files = Files::from([(&a, pending), (&b, pending)]);
    let v = View {
        idle: true,
        turn: 5,
        ..View::default()
    };
    let mut idle = end_turn(&files, 7, false, false, None);
    files.get_mut(&b).unwrap().queued = false;
    let mut waiter = IdleWait::new(0, 1000, Some(5));
    let IdleAction::Pending {
        trim: Some(next), ..
    } = waiter.poll(0, Some(&v), &idle, &files, &[])
    else {
        panic!()
    };
    assert_eq!(next.owed.keys().collect::<Vec<_>>(), [&a]);
    idle = next;
    files.get_mut(&a).unwrap().queued = false;
    let entries = [delta(&b), delta(&a)];
    assert_eq!(
        waiter.poll(250, Some(&v), &idle, &files, &entries),
        IdleAction::Wake(vec![1])
    );
    assert_eq!(
        waiter.poll(500, Some(&v), &idle, &files, &entries),
        IdleAction::Silent
    );
}

fn delta(file: &JsString) -> Delta<'_> {
    Delta {
        file,
        first: false,
        retired: false,
        observed_at: 7,
    }
}

#[test]
fn rekey_excludes_an_idle_wake_but_not_a_live_changed_failure() {
    use squeal_keys::volatile::TempRoots;
    let roots = TempRoots::new(&["/tmp"]);
    let (a, k, l) = (
        JsString::from("a"),
        JsString::from("K"),
        JsString::from("L"),
    );
    let mut files = Files::from([(
        &a,
        File {
            key: Some(Some(&k)),
            queued: true,
            ..Default::default()
        },
    )]);
    let idle = end_turn(&files, 7, true, false, Some(500));
    let v = View {
        idle: true,
        handoff_ms: idle.handoff_ms,
        revision: 8,
        ..Default::default()
    };
    let open = Required {
        tests: &["e2e"],
        open_tests: &["e2e"],
        ..Default::default()
    };
    let mut slow = Slow::begin(Harness::ClaudeCode, 500, 0, 1000.0, &open).unwrap();
    assert!(matches!(slow.poll(500, &v, &open), SlowAction::Pending(_)));
    files.insert(
        &a,
        File {
            key: Some(Some(&l)),
            ..Default::default()
        },
    );
    assert!(!idle.waited_for(
        &Delta {
            first: true,
            ..delta(&a)
        },
        &files
    ));
    let mut waiter = IdleWait::new(500, 1000, Some(0));
    assert!(matches!(
        waiter.poll(520, Some(&v), &idle, &files, &[delta(&a)]),
        IdleAction::Pending { trim: Some(_), .. }
    ));
    let prior = JsString::from("Error: port 333 @ path:1:2");
    let same = JsString::from("Error: port <port> @ path:1:2");
    assert!(!untold(&roots, Some(&same), Some(Some(&prior))));
    let changed = JsString::from_utf16(same.units().chain([0xd800]).collect());
    assert!(untold(&roots, Some(&changed), Some(Some(&prior))));
    assert!(untold(&roots, None, None));
    assert!(!untold(&roots, None, Some(None)));
    let failed = Required {
        open_tests: &[],
        untold_tests: &["e2e"],
        ..open
    };
    let SlowAction::TakeTurn(hold) = slow.poll(520, &v, &failed) else {
        panic!()
    };
    assert_eq!(hold.groups, ["e2e"]);
    assert_eq!(hold.revision, 8);
    assert!(matches!(hold.cause, Cause::Failed { .. }));
}

#[test]
fn legacy_keys_nulls_late_listings_and_pending_only_continuation() {
    let (a, b, c, d) = (
        JsString::from("a"),
        JsString::from("b"),
        JsString::from("c"),
        JsString::from("d"),
    );
    let mut files = Files::from([
        (
            &a,
            File {
                key: Some(None),
                pending_check: true,
                ..Default::default()
            },
        ),
        (
            &b,
            File {
                key: Some(Some(&b)),
                undelivered: true,
                ..Default::default()
            },
        ),
        (
            &c,
            File {
                key: Some(None),
                queued: true,
                ..Default::default()
            },
        ),
    ]);
    let mut idle = end_turn(&files, 7, true, false, None);
    assert_eq!(idle.owed.len(), 2);
    assert!(idle.waited_for(&delta(&a), &files));
    assert!(idle.waited_for(&delta(&b), &files));
    let continued = end_turn(&files, 7, true, true, None);
    assert_eq!(continued.owed.len(), 1);
    assert!(!continued.waited_for(&delta(&b), &files));
    files.remove(&a);
    assert!(!idle.waited_for(&delta(&a), &files));
    idle.owed.insert(a.clone(), Saved::Legacy);
    assert!(idle.waited_for(&delta(&a), &files));
    let new = Delta {
        first: true,
        ..delta(&d)
    };
    assert!(idle.waited_for(&new, &files));
    assert!(!idle.waited_for(
        &Delta {
            retired: true,
            ..new
        },
        &files
    ));
    assert!(!idle.waited_for(
        &Delta {
            observed_at: 8,
            ..new
        },
        &files
    ));
}

#[test]
fn grace_and_timeout_are_absolute_and_prompts_invalidate_even_a_new_idle() {
    let mut waiter = IdleWait::new(0, 11000, None);
    let idle = Idle::default();
    let files = Files::new();
    let mut v = View {
        turn: 1,
        ..Default::default()
    };
    assert_eq!(
        waiter.poll(9999, None, &idle, &files, &[]),
        IdleAction::Pending {
            wait: Pending {
                by_ms: 10000,
                retry_ms: 1
            },
            trim: None
        }
    );
    assert!(matches!(
        waiter.poll(10000, Some(&v), &idle, &files, &[]),
        IdleAction::Pending {
            wait: Pending { by_ms: 11000, .. },
            ..
        }
    ));
    assert_eq!(
        waiter.poll(11000, Some(&v), &idle, &files, &[]),
        IdleAction::TouchSeen
    );
    let mut gone = IdleWait::new(0, 20000, None);
    assert_eq!(
        gone.poll(10000, None, &idle, &files, &[]),
        IdleAction::Silent
    );
    let mut interrupted = IdleWait::new(0, 1000, Some(v.turn));
    v.turn += 1;
    v.idle = true;
    assert_eq!(
        interrupted.poll(50, Some(&v), &idle, &files, &[]),
        IdleAction::Silent
    );
    let mut ended = IdleWait::new(0, 1000, Some(2));
    assert_eq!(
        ended.poll(500, None, &idle, &files, &[]),
        IdleAction::Silent
    );
}

#[test]
fn idle_and_slow_take_only_one_turn_holds_survive_lost_output() {
    let f = JsString::from("f");
    let files = Files::from([(
        &f,
        File {
            key: Some(Some(&f)),
            undelivered: true,
            ..Default::default()
        },
    )]);
    let idle = end_turn(&files, 7, false, false, Some(0));
    let failed = Required {
        tests: &["slow"],
        untold_tests: &["slow"],
        max_holds: 2,
        ..Default::default()
    };
    for first_slow in [true, false] {
        let mut v = View {
            idle: true,
            handoff_ms: Some(0),
            ..Default::default()
        };
        let mut slow = Slow::begin(Harness::ClaudeCode, 0, 0, 0.0, &failed).unwrap();
        let mut wake = IdleWait::new(0, 1000, Some(0));
        let change = if first_slow {
            assert!(matches!(slow.poll(0, &v, &failed), SlowAction::TakeTurn(_)));
            Take::Hold
        } else {
            assert_eq!(
                wake.poll(0, Some(&v), &idle, &files, &[delta(&f)]),
                IdleAction::Wake(vec![0])
            );
            Take::Resume
        };
        v.holds = change.holds(v.holds);
        v.idle = false;
        v.turn += 1;
        assert_eq!(slow.poll(10, &v, &failed), SlowAction::Silent);
        assert_eq!(
            wake.poll(10, Some(&v), &idle, &files, &[delta(&f)]),
            IdleAction::Silent
        );
        assert_eq!(Take::Resume.holds(v.holds), u64::from(first_slow));
        assert_eq!(Take::Prompt.holds(v.holds), 0);
    }
}
