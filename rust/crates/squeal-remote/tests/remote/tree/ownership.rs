use super::*;
use lock::{host_runs, locked};
use owner::*;
use std::{collections::HashSet, io, sync::mpsc, thread};

fn attach(root: &Path, id: &str) -> HandOver {
    hand_over(root, &claimant(id), &HashSet::new(), host_runs, |_| Ok(())).unwrap()
}

#[test]
fn dead_unowned_and_live_locks_are_distinct() {
    let d = tempdir().unwrap();
    let at = d.path().join("install.lock");
    let breaker = at.with_added_extension("break");
    assert!(!host_runs("no-pid"));
    assert!(!host_runs("999999999-ended"));
    assert!(host_runs(&format!("{}-live", std::process::id())));
    fs::write(&at, "999999999 stale\n").unwrap();
    fs::write(&breaker, "").unwrap();
    old(&breaker);
    let guard = locked(&at).unwrap();
    assert!(!breaker.exists());
    let held = fs::read_to_string(&at).unwrap();
    assert!(held.starts_with(&format!("{} ", std::process::id())));
    old(&at);
    thread::scope(|s| {
        let (tx, rx) = mpsc::channel();
        let p = &at;
        let other = s.spawn(move || {
            let _guard = locked(p).unwrap();
            tx.send(()).unwrap();
        });
        assert!(rx.recv_timeout(Duration::from_millis(150)).is_err());
        fs::write(&at, "").unwrap();
        drop(guard); // A different publisher has created its file, not yet written.
        assert!(rx.recv_timeout(Duration::from_millis(150)).is_err());
        old(&at);
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        other.join().unwrap();
    });
    assert!(!at.exists());
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 0);
}

#[test]
fn publication_is_invalidated_before_sweeping_and_retried_on_crash() {
    let d = tempdir().unwrap();
    let r = d.path().join("root");
    let at = d.path().join("owner.json");
    put(&r, "stray", "x");
    let a = attach(&r, "A");
    assert!(!a.switched);
    assert!(r.join("stray").exists());
    assert_eq!(a.hold.mark.len_utf16(), 16);
    assert!(holds(&r, &a.hold));
    put(d.path(), "runs/999999999-old/log", "log");
    let b = hand_over(
        &r,
        &claimant("B"),
        &HashSet::new(),
        |_| {
            assert!(!holds(&r, &a.hold));
            assert_eq!(read_owner(&at), None);
            false
        },
        |h| {
            assert_eq!(
                fs::read_to_string(&at)?,
                format!(
                    "{{\"worktreeId\":\"\",\"taking\":\"B\",\"mark\":\"{}\"}}\n",
                    h.hold.mark
                )
            );
            Err(io::Error::other("crash"))
        },
    );
    assert!(b.is_err());
    put(&r, "stray", "x");
    let b = attach(&r, "B");
    assert!(b.switched);
    assert_eq!(b.deleted, 1);
    assert!(!r.join("stray").exists());
    assert_eq!(read_owner(&at).unwrap(), "B");
    assert!(holds(&r, &b.hold));
    let next = attach(&r, "A");
    assert_ne!(a.hold, next.hold);
    assert!(!holds(&r, &a.hold));
    assert!(!holds(&r, &b.hold));
    assert!(!mark_dirty(&r, &a.hold).unwrap());
    assert_eq!(
        sweep_dirty(&r, &b.hold, || (HashSet::new(), ()), |_, _| panic!()).unwrap(),
        None
    );
    for raw in ["not-json", "{}", "null"] {
        fs::write(&at, raw).unwrap();
        assert!(!holds(&r, &next.hold))
    }
    fs::remove_file(&at).unwrap();
    assert!(!holds(&r, &next.hold));
}

#[test]
fn concurrent_attach_preserves_one_mark_and_sweeps_once() {
    for before in [None, Some("A"), Some("B")] {
        let d = tempdir().unwrap();
        let r = d.path().join("root");
        put(&r, "stray", "x");
        if let Some(id) = before {
            put(
                d.path(),
                "owner.json",
                &format!("{{\"worktreeId\":\"{id}\"}}"),
            )
        }
        let (a, b) = thread::scope(|s| {
            let a = s.spawn(|| attach(&r, "A"));
            let b = attach(&r, "A");
            (a.join().unwrap(), b)
        });
        assert_eq!(a.hold, b.hold);
        assert!(holds(&r, &a.hold));
        assert_eq!(a.deleted + b.deleted, usize::from(before == Some("B")));
        assert_eq!(a.switched != b.switched, before == Some("B"));
        assert!(!d.path().join("owner.lock").exists());
    }
}

#[test]
fn dirty_persists_until_settlement_under_lock() {
    let d = tempdir().unwrap();
    let r = d.path().join("root");
    fs::create_dir(&r).unwrap();
    let a = attach(&r, "A");
    assert!(mark_dirty(&r, &a.hold).unwrap());
    assert!(holds(&r, &a.hold));
    let locked = || assert!(d.path().join("owner.lock").exists());
    assert!(
        sweep_dirty(
            &r,
            &a.hold,
            || {
                locked();
                (HashSet::new(), ())
            },
            |_, _| {
                locked();
                Err(io::Error::other("crash"))
            }
        )
        .is_err()
    );
    let next = attach(&r, "A");
    assert!(next.cleaned);
    assert_eq!(next.hold, a.hold);
    assert!(!attach(&r, "A").cleaned);
}

#[test]
fn sole_removes_old_trees_only_at_new_owner_attach() {
    let d = tempdir().unwrap();
    let r = d.path().join("trees/mine/root");
    fs::create_dir_all(&r).unwrap();
    for id in ["A", "B"] {
        put(d.path(), "trees/other/root/a", "x");
        let mut o = claimant(id);
        o.sole = true;
        hand_over(&r, &o, &HashSet::new(), host_runs, |_| Ok(())).unwrap();
        assert!(!d.path().join("trees/other").exists());
        put(d.path(), "trees/other/root/a", "x");
        hand_over(&r, &o, &HashSet::new(), host_runs, |_| Ok(())).unwrap();
        assert!(d.path().join("trees/other").exists());
    }
}
