use super::*;
use std::{
    os::unix::fs::PermissionsExt,
    sync::{Arc, mpsc},
    time::Duration,
};

#[test]
fn read_only_registry_counts_candidates_but_reports_no_removals() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("v1");
    let db = Registry::new(&path);
    let s = settings();
    let ctx = context(&s);
    let mut m = tracked(&tmp.path().join("missing"));
    m.provider = "command".into();
    db.record(m).unwrap();
    db.claim_slot(
        SlotClaimant::new("p", "repo", "A", tmp.path()),
        ctx.clock,
        || Some(1),
    )
    .unwrap();
    let before = fs::read(&path).unwrap();
    fs::set_permissions(tmp.path(), fs::Permissions::from_mode(0o500)).unwrap();
    let result = db.prune(ctx, false, |_, _| panic!());
    fs::set_permissions(tmp.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let out = result.unwrap();
    assert_eq!((out.gone, out.slots, out.aborted), (1, 1, false));
    assert!(
        matches!(out.outcomes.as_slice(),[(_, Outcome::Failed(PruneCause::WorktreeRemoved,why))] if why.starts_with("not claimed: EACCES")),
        "{out:?}"
    );
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn prune_returns_before_gated_release_and_late_success_does_not_forget() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("v1");
    let db = Registry::new(&path);
    let s = settings();
    db.record(tracked(tmp.path())).unwrap();
    let mut next = tracked(tmp.path());
    next.id = "later".into();
    next.worktree_id = "later".into();
    db.record(next).unwrap();
    let (open, gate) = mpsc::channel();
    let (started, calls) = mpsc::channel();
    let (send, done) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    std::thread::scope(|scope| {
        let cancel = stop.clone();
        let s = &s;
        scope.spawn(move || {
            let result = db
                .cancellable(&cancel)
                .prune(context(s), false, move |r, _| {
                    started.send(r.id.clone()).unwrap();
                    gate.recv().unwrap();
                    Ok(())
                });
            send.send(result).unwrap();
        });
        assert_eq!(calls.recv_timeout(Duration::from_secs(2)).unwrap(), "box");
        // Abort from outside the release. A synchronous callback deadlocks here.
        stop.store(true, Ordering::Release);
        let result = done.recv_timeout(Duration::from_secs(1));
        open.send(()).unwrap();
        let result = result.unwrap().unwrap();
        assert!(result.aborted && result.outcomes.is_empty());
    });
    assert!(matches!(
        calls.recv_timeout(Duration::from_secs(1)),
        Err(mpsc::RecvTimeoutError::Disconnected)
    ));
    let rows = db.read().machines;
    assert_eq!(rows[0].status, Deleting);
    assert_ne!(rows[1].status, Deleting);
    let result = db.prune(context(&s), false, |_, _| Ok(())).unwrap();
    assert_eq!(result.unused, 2);
    assert!(db.read().machines.is_empty());
}
