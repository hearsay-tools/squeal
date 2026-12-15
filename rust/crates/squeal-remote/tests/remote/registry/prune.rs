use super::*;
use squeal_remote::{
    lease::{LeaseClock, Liveness, *},
    provider::{MachineStatus::*, ReleaseReason},
    prune_unused::*,
    settings::{RemoteSettings, parse_settings},
};
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

fn context(settings: &RemoteSettings) -> UnusedContext<'_> {
    UnusedContext {
        settings,
        automatic: true,
        clock: LeaseClock {
            here: "here",
            now: 10 * 3_600_000,
            daemon_live: &|_| Liveness::Absent,
        },
    }
}
fn settings() -> RemoteSettings {
    parse_settings(
        r#"{"repositories":{"repo":{"target":"host","deleteUnusedHours":2}},"pools":{"cloud":{"provider":"agent37","keep":0}}}"#,
    )
}
fn tracked(root: &Path) -> MachineRecord {
    let mut m = machine();
    m.provider = "ssh".into();
    m.worktree_root = root.to_str().unwrap().into();
    m.scope = Some("here".into());
    m.lease = None;
    m
}
#[test]
fn idle_limits_scope_and_unreadable_daemons() {
    let settings = settings();
    let mut ctx = context(&settings);
    let mut m = tracked(Path::new("/w"));
    let now = ctx.clock.now;
    ctx.clock.daemon_live = &|_| panic!("under limit or foreign");
    m.status = Detached;
    m.detached_at = Some(now as f64 - 1000.);
    assert_eq!(unused_cause(&m, ctx), Ok(None));
    m.detached_at = None;
    m.scope = None;
    ctx.automatic = false;
    let cause = unused_cause(&m, ctx).unwrap().unwrap();
    assert_eq!(
        cause_text(cause, "/w"),
        "of worktree /w, no daemon for 9 h 59 min"
    );
    m.status = Awake;
    assert_eq!(unused_cause(&m, ctx), Ok(None));
    ctx.automatic = true;
    ctx.clock.daemon_live = &|_| Liveness::Unknown;
    assert_eq!(
        unused_cause(&m, ctx),
        Err("its worktree's daemon could not be read")
    );
    ctx.clock.daemon_live = &|_| Liveness::Alive;
    assert_eq!(unused_cause(&m, ctx), Ok(None));
    ctx.clock.daemon_live = &|_| Liveness::Absent;
    assert!(matches!(
        unused_cause(&m, ctx),
        Ok(Some(PruneCause::Unused {
            how: How::Crashed,
            ..
        }))
    ));
    let disabled = parse_settings(r#"{"repositories":{"repo":{"target":"host","keepHours":0}}}"#);
    assert_eq!(unused_cause(&m, context(&disabled)), Ok(None));
}
#[test]
fn claims_exclude_reuse_and_recheck_liveness_scope_timestamps_and_path() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("v1");
    let db = Registry::new(&path);
    let s = settings();
    let mut ctx = context(&s);
    let m = tracked(d.path());
    db.record(m.clone()).unwrap();
    let cause = unused_cause(&m, ctx).unwrap().unwrap();
    ctx.clock.daemon_live = &|_| Liveness::Alive;
    assert!(matches!(
        db.claim_for_delete(&m, cause, ctx).unwrap(),
        DeleteClaim::Kept(_)
    ));
    ctx.clock.daemon_live = &|_| Liveness::Absent;
    let used = db.claim_for_use(&m, 100).unwrap().unwrap();
    assert_eq!(used.status, Awake);
    assert!(matches!(
        db.claim_for_delete(&m, cause, ctx).unwrap(),
        DeleteClaim::Kept(_)
    ));
    assert!(matches!(
        db.claim_for_delete(&used, PruneCause::WorktreeRemoved, ctx)
            .unwrap(),
        DeleteClaim::Kept(_)
    ));
    db.change(|rows| rows[0].scope = Some("other".into()))
        .unwrap();
    assert!(matches!(
        db.claim_for_delete(&used, cause, ctx).unwrap(),
        DeleteClaim::Skip
    ));
    db.record(m.clone()).unwrap();
    assert!(matches!(
        db.claim_for_delete(&m, cause, ctx).unwrap(),
        DeleteClaim::Claimed(_)
    ));
    assert_eq!(db.claim_for_use(&m, 100).unwrap().unwrap().status, Deleting);
    assert!(
        db.claim_before_use(&m, 100, |_| Err("failed".into()), |_| {})
            .is_err()
    );
    let id = db
        .claim_before_use(
            &m,
            100,
            |r| {
                assert_eq!(r.status, Deleting);
                db.change(|rows| rows[0].id = "new".into())?;
                Ok(())
            },
            |line| assert!(line.contains("acquiring another")),
        )
        .unwrap();
    assert_eq!(id.as_ref().and_then(|s| s.as_str()), Some("box"));
    assert_eq!(db.read().machines[0].id, "new");
}
#[test]
fn prune_orders_missing_before_unused_and_preserves_inflight_replacements() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("v1");
    let db = Registry::new(&path);
    let s = settings();
    let ctx = context(&s);
    let mut a = tracked(d.path());
    a.scope = None;
    db.record(a.clone()).unwrap();
    let mut b = tracked(&d.path().join("gone"));
    b.worktree_id = "w2".into();
    b.id = "gone".into();
    db.record(b.clone()).unwrap();
    let mut c = machine();
    c.pool = Some("cloud".into());
    c.lease = None;
    db.record(c).unwrap();
    db.claim_slot(
        SlotClaimant::new("pool", "repo", "w", d.path()),
        ctx.clock,
        || Some(1),
    )
    .unwrap();
    let before = fs::read(&path).unwrap();
    let dry = db.prune(ctx, true, |_, _| panic!()).unwrap();
    assert_eq!((dry.gone, dry.unused, dry.evicted, dry.slots), (1, 2, 1, 1));
    assert_eq!(fs::read(&path).unwrap(), before);
    let mut called = vec![];
    let result = db
        .prune(ctx, false, |r, reason| {
            called.push((r.id.clone(), reason));
            if r.id == "gone" {
                db.change(|rows| {
                    let old = rows.iter_mut().find(|r| r.id == "gone").unwrap();
                    old.scope = Some("away".into());
                })?;
                db.claim_for_use(&a, ctx.clock.now)?;
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(
        called,
        [
            ("gone".into(), ReleaseReason::WorktreeRemoved),
            ("box".into(), ReleaseReason::Unused)
        ]
    );
    assert_eq!(result.outcomes.len(), 4);
    assert_eq!(db.read().machines.len(), 2);
}
#[test]
fn abort_leaves_deleting_and_next_prune_finishes_it() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("v1");
    let db = Registry::new(&path);
    let s = settings();
    let ctx = context(&s);
    db.record(tracked(d.path())).unwrap();
    let stop = AtomicBool::new(false);
    let result = db
        .cancellable(&stop)
        .prune(ctx, false, |_, _| {
            stop.store(true, Ordering::Release);
            Ok(())
        })
        .unwrap();
    assert!(result.aborted);
    assert_eq!(db.read().machines[0].status, Deleting);
    let result = db
        .prune(ctx, false, |r, _| {
            assert_eq!(r.status, Deleting);
            Ok(())
        })
        .unwrap();
    assert_eq!(result.unused, 1);
    assert!(db.read().machines.is_empty());
}

#[test]
fn first_prune_edit_fences_late_heartbeats_and_new_owners() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("v1");
    let db = Registry::new(&path);
    let s = settings();
    let ctx = context(&s);
    db.record(machine()).unwrap();
    db.claim_slot(
        SlotClaimant::new("p", "repo", "w", d.path()),
        ctx.clock,
        || Some(1),
    )
    .unwrap();
    let old = db.read().machines;
    let mut rows = old.clone();
    rows[0].lease.as_mut().unwrap().scope = "reclaimed".into();
    rows[1].lease.as_mut().unwrap().lease_seen_at += 0.5;
    claiming(&mut rows, &old, Some("here"), &old);
    assert!(rows[0].lease.is_some());
    assert_eq!(
        rows[0].scope.as_ref().and_then(|s| s.as_str()),
        Some("here")
    );
    assert!(dropping_slots(&mut rows, &old).is_empty());
    let fresh = rows.clone();
    assert_eq!(dropping_slots(&mut rows, &fresh).len(), 1);
    claiming(&mut rows, &[], None, &fresh);
    assert!(rows[0].lease.is_none());
}

#[test]
fn cancellation_while_locked_and_replaced_path_do_not_call_provider() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("v1");
    let db = Registry::new(&path);
    let s = settings();
    let ctx = context(&s);
    let root = d.path().join("missing");
    let a = tracked(&root);
    db.record(a.clone()).unwrap();
    let lock = lock::try_lock(&path.with_added_extension("lock"))
        .unwrap()
        .unwrap();
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let waiting = scope.spawn(|| {
            db.cancellable(&stop)
                .prune(context(&s), false, |_, _| panic!())
                .unwrap()
        });
        std::thread::sleep(std::time::Duration::from_millis(10));
        stop.store(true, Ordering::Release);
        assert!(waiting.join().unwrap().aborted);
    });
    drop(lock);
    fs::create_dir(&root).unwrap();
    assert!(matches!(
        db.claim_for_delete(&a, PruneCause::WorktreeRemoved, ctx).unwrap(),
        DeleteClaim::Kept(why) if why == "its worktree is there again"
    ));
    db.change(|rows| rows[0].id = "different".into()).unwrap();
    assert!(matches!(
        db.claim_for_delete(&a, PruneCause::WorktreeRemoved, ctx).unwrap(),
        DeleteClaim::Kept(why) if why == "replaced by machine different"
    ));
}
