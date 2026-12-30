use super::*;
use squeal_remote::{
    lease::{Liveness, is_slot},
    pool_router::*,
    pools::{RemotePool, RemoteStack, WhenFull},
    settings::LaneStart,
};
fn local(name: &str) -> RemotePool {
    RemotePool::Local {
        name: name.into(),
        max_leases: Some(1),
    }
}
fn stack(d: &Path, id: &str, pools: Vec<RemotePool>) -> RouterOptions {
    let mut o = RouterOptions::new(
        env(d),
        "repo",
        RemoteStack {
            pools,
            start: LaneStart::OnDemand,
            when_full: WhenFull::Wait,
            list_when_dormant: true,
        },
    );
    o.worktree_id = id.into();
    o.room.daemon_live = Some(Arc::new(|_| Liveness::Alive));
    o
}
#[test]
fn a_full_local_pool_passes_to_the_next_without_waiting() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let router = |id| {
        create_pool_router::<SharedMachine>(
            stack(d, id, vec![local("a"), local("b")]),
            |_| unreachable!(),
        )
        .unwrap()
    };
    let a = router("a");
    let b = router("b");
    assert!(a.dormant());
    assert!(cloud::rows(d).is_empty());
    a.wake();
    b.wake();
    assert_eq!(a.bound_pool().as_deref(), Some("a"));
    assert_eq!(b.bound_pool().as_deref(), Some("b"));
    assert!(b.summary().contains("passed a full 1/1"));
    assert_eq!(cloud::rows(d).iter().filter(|r| is_slot(r)).count(), 2);
    a.release().unwrap();
    b.release().unwrap();
    assert!(cloud::rows(d).is_empty());
}

use squeal_remote::{
    connect::slot_tree_dir,
    exec_host::ExecBeginOutcome,
    pools::LanePool,
    settings::{RemoteRunner, pools_settings_path},
};
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};
use tempfile::tempdir;
fn remote(name: &str, cap: Option<usize>) -> RemotePool {
    let mut pool = LanePool::legacy(&lane_of(&squeal_json::object! {"target"=>name}).unwrap().0);
    pool.name = Some(name.into());
    pool.max_leases = cap;
    RemotePool::Remote(Box::new(pool))
}
fn static_router(o: RouterOptions) -> PoolRouter<SharedMachine> {
    create_pool_router(o, |c| share_machine(c.share_options("v22"))).unwrap()
}
#[test]
fn slot_trees_follow_the_slot_through_release_and_reuse() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let open = |id, cap| {
        let r = static_router(stack(d, id, vec![remote("box", cap)]));
        r.wake();
        let tree = r.remote().unwrap().current().unwrap().places.tree;
        (r, tree)
    };
    let (a, t0) = open("a", Some(2));
    let (b, t1) = open("b", Some(2));
    assert_eq!(t0, Some(slot_tree_dir(".squeal-remote", "repo", 0)));
    assert_eq!(t1, Some(slot_tree_dir(".squeal-remote", "repo", 1)));
    a.release().unwrap();
    let (c, reused) = open("c", Some(2));
    assert_eq!(reused, t0);
    b.release().unwrap();
    c.release().unwrap();
    let (u, no) = open("u", None);
    assert_eq!(no, None);
    u.release().unwrap();
}
#[test]
fn the_line_names_the_pool_that_is_prepared_and_a_failed_one_no_longer() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let mut o = stack(d, "a", vec![remote("one", None), remote("two", None)]);
    let said = Arc::new(std::sync::Mutex::new(Vec::new()));
    let lines = said.clone();
    o.say = Arc::new(move |line, topic| {
        if topic == squeal_remote::summary::REMOTE_SUMMARY_TOPIC {
            lines.lock().unwrap().push(line.to_owned())
        }
    });
    let r = create_pool_router(o, |c: PoolContext| {
        if c.lane.name.as_deref() == Some("one") {
            return Err("no route".into());
        }
        share_machine(c.share_options("v22"))
    })
    .unwrap();
    r.wake();
    let said = said.lock().unwrap().clone();
    let finding = "stack: finding a free pool of one, two";
    let preparing = |pool| {
        format!("stack: preparing pool {pool} (copying the repository, checking dependencies)")
    };
    assert_eq!(
        said[1..5],
        [
            finding.to_owned(),
            preparing("one"),
            finding.to_owned(),
            preparing("two")
        ],
        "{said:?}"
    );
    assert!(said[5].starts_with("pool two: "), "{said:?}");
    r.release().unwrap();
}
#[test]
fn wait_is_dormant_exec_refuses_without_waiting_then_timer_rebinds_once() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let a = static_router(stack(d, "a", vec![local("here")]));
    a.wake();
    let mut o = stack(d, "b", vec![local("here")]);
    let (tx, rx) = mpsc::channel();
    o.on_bound = Arc::new(move || tx.send(()).unwrap());
    o.lease_retry = Duration::from_millis(10);
    let b = static_router(o);
    assert!(
        matches!(b.exec_begin("x").unwrap(),ExecBeginOutcome::Refused(why) if why.to_string().contains("here 1/1"))
    );
    assert!(b.dormant());
    assert!(b.why().unwrap().contains("waiting for lease"));
    let wrapped = b.wrap(Arc::new(1), |_| panic!());
    assert!(matches!(
        wrapped.dispatch(AsyncMember::Run),
        Dispatch::UnboundRun {
            waits_for_lease: true,
            ..
        }
    ));
    assert!(matches!(
        wrapped.dispatch(AsyncMember::Affected),
        Dispatch::UnboundPlan {
            waits_for_lease: true,
            ..
        }
    ));
    assert!(matches!(
        wrapped.dispatch(AsyncMember::Invalidate),
        Dispatch::NoRecreatedProjects
    ));
    a.release().unwrap();
    rx.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(b.bound_pool().unwrap(), "here");
    assert!(matches!(
        b.exec_begin("y").unwrap(),
        ExecBeginOutcome::Local(_)
    ));
    b.release().unwrap();
    assert!(rx.try_recv().is_err());
}
#[test]
fn not_run_requires_a_new_wake_and_local_fallback_has_no_slot() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let open = |id, when| {
        let mut o = stack(d, id, vec![local("one")]);
        o.stack.when_full = when;
        o.stack.start = LaneStart::Eager;
        let r = static_router(o);
        r.settled();
        r
    };
    let a = open("a", WhenFull::Wait);
    let b = open("b", WhenFull::NotRun);
    let c = open("c", WhenFull::Local);
    assert!(b.dormant());
    assert!(c.bound());
    assert!(c.bound_pool().is_none());
    assert_eq!(cloud::rows(d).len(), 1);
    a.release().unwrap();
    assert!(!b.bound());
    b.wake();
    assert_eq!(b.bound_pool().unwrap(), "one");
    b.release().unwrap();
    c.release().unwrap();
}
#[test]
fn live_policy_checks_before_claim_and_skips_a_missing_runner() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    for (allowed, reason) in [
        (true, "lacks pytest"),
        (false, "forbidden (remote.allowed: false)"),
    ] {
        let mut o = stack(d, "a", vec![remote("lan", Some(2)), local("here")]);
        o.allowed = Arc::new(move || allowed);
        o.used = Arc::new(|| vec![RemoteRunner::Pytest]);
        let r = create_pool_router::<SharedMachine>(o, |_| panic!()).unwrap();
        assert!(matches!(
            r.exec_begin("token").unwrap(),
            ExecBeginOutcome::Local(_)
        ));
        assert!(r.summary().contains(reason));
        r.release().unwrap();
    }
    let mut o = stack(d, "a", vec![remote("lan", Some(2))]);
    o.allowed = Arc::new(|| false);
    let r = static_router(o);
    r.wake();
    assert!(r.bound());
    assert_eq!(r.bound_pool(), None);
    assert!(cloud::rows(d).is_empty());
    r.release().unwrap();
}
#[test]
fn unavailable_pools_rest_one_minute_across_walks() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let mut o = stack(d, "a", vec![remote("bad", Some(1))]);
    let now = Arc::new(AtomicUsize::new(0));
    let clock = now.clone();
    o.room.now = Arc::new(move || clock.load(Ordering::Acquire) as i64);
    o.lease_retry = Duration::from_millis(10);
    let calls = Arc::new(AtomicUsize::new(0));
    let n = calls.clone();
    let r = create_pool_router(o, move |c| {
        if n.fetch_add(1, Ordering::AcqRel) == 0 {
            Err("offline".into())
        } else {
            share_machine(c.share_options("v22"))
        }
    })
    .unwrap();
    r.wake();
    assert!(cloud::rows(d).is_empty());
    now.store(59999, Ordering::Release);
    r.wake();
    assert_eq!(calls.load(Ordering::Acquire), 1);
    // The rest does not hide what it is for (032-1091).
    let why = "bad unreachable (offline), tried less than a minute ago";
    assert!(r.summary().contains(why), "{}", r.summary());
    now.store(60000, Ordering::Release);
    until(|| r.bound());
    assert_eq!(calls.load(Ordering::Acquire), 2);
    r.release().unwrap();
}
#[test]
fn edits_to_loaded_caps_and_slot_heartbeat_are_live() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let path = pools_settings_path(&env(d));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let open = |id| {
        let mut o = stack(
            d,
            id,
            vec![RemotePool::Local {
                name: "here".into(),
                max_leases: None,
            }],
        );
        o.heartbeat = Duration::from_millis(10);
        o.lease_retry = Duration::from_millis(10);
        static_router(o)
    };
    let a = open("a");
    let b = open("b");
    std::fs::write(
        &path,
        r#"{"pools":{"here":{"provider":"local","maxLeases":1}}}"#,
    )
    .unwrap();
    a.wake();
    b.wake();
    assert!(b.dormant());
    let at = cloud::rows(d)[0].created_at;
    until(|| cloud::rows(d)[0].lease.as_ref().unwrap().lease_seen_at > at);
    std::fs::write(&path, r#"{"pools":{"here":{"provider":"local"}}}"#).unwrap();
    until(|| b.bound());
    a.release().unwrap();
    b.release().unwrap();
    assert!(cloud::rows(d).is_empty());
}
mod members;
