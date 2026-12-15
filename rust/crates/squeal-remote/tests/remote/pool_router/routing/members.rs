use super::*;
use squeal_remote::{
    connect::Result,
    exec_host::{ExecEndOutcome, ExecLanes},
    settings::WhenLost,
    summary::{LaneReport, LaneState},
};
use std::sync::atomic::AtomicBool;
struct Pool {
    context: PoolContext,
    share: Arc<SharedMachine>,
    lanes: ExecLanes,
    hold: Arc<AtomicBool>,
    probing: Arc<AtomicBool>,
}
impl Pool {
    fn new(
        context: PoolContext,
        hold: Arc<AtomicBool>,
        probing: Arc<AtomicBool>,
    ) -> Result<Arc<Self>> {
        let o = context.share_options("v22");
        let share = if o.lane.provider == "command" {
            cloud::start(o)
        } else {
            share_machine(o)?
        };
        let slot = context.slot.clone();
        let lanes = ExecLanes::new(
            share.clone(),
            context.lane.name.as_ref().map(Into::into),
            move || slot.when_lost(WhenLost::NotRun),
            |_| Err("test open failed".into()),
            Arc::new(|_| {}),
        );
        Ok(Arc::new(Self {
            context,
            share,
            lanes,
            hold,
            probing,
        }))
    }
    fn name(&self) -> &str {
        self.context.lane.name.as_deref().unwrap()
    }
}
impl PoolRemote for Pool {
    fn share(&self) -> &SharedMachine {
        &self.share
    }
    fn first_connect(&self) -> Option<LaneReport> {
        self.probing.store(true, Ordering::Release);
        until(|| self.share.ending() || !self.hold.load(Ordering::Acquire));
        let state = match self.name() {
            "down" => LaneState::Unreachable,
            "refused" => LaneState::Refused,
            _ => return None,
        };
        Some(LaneReport::new(state))
    }
    fn summarize(&self) {
        (self.context.summary)(self.name())
    }
    fn exec_lanes(&self) -> Option<&ExecLanes> {
        Some(&self.lanes)
    }
}
#[test]
fn unreachable_unbinds_refused_binds_and_async_members_join_the_walk() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let o = stack(
        d,
        "a",
        vec![
            remote("down", Some(1)),
            remote("refused", Some(1)),
            local("here"),
        ],
    );
    let hold = Arc::new(AtomicBool::new(true));
    let probing = Arc::new(AtomicBool::new(false));
    let (h, p) = (hold.clone(), probing.clone());
    let router = create_pool_router(o, move |c| Pool::new(c, h.clone(), p.clone())).unwrap();
    let runner = router.wrap(Arc::new("here".to_owned()), |r| {
        Arc::new(r.name().to_owned())
    });
    router.start_walk();
    until(|| probing.load(Ordering::Acquire));
    assert!(router.dormant());
    assert_eq!(*runner.current(), "here");
    let late = router.wrap(Arc::new("here".to_owned()), |r| {
        Arc::new(r.name().to_owned())
    });
    assert_eq!(AsyncMember::ALL.len(), 12);
    let join = std::thread::spawn(move || {
        for &member in AsyncMember::ALL {
            assert!(matches!(runner.dispatch(member),Dispatch::Call(r) if *r=="refused"));
        }
        runner
    });
    hold.store(false, Ordering::Release);
    let runner = join.join().unwrap();
    assert_eq!(*runner.current(), "refused");
    assert_eq!(*late.current(), "refused");
    assert_eq!(router.bound_pool().unwrap(), "refused");
    assert!(router.summary().contains("down unreachable"));
    assert_eq!(cloud::rows(d).len(), 1);
    let after = router.wrap(Arc::new(false), |_| Arc::new(true));
    assert!(*after.current());
    router.release().unwrap();
    assert!(cloud::rows(d).is_empty());
}
#[test]
fn exit_aborts_attempt_and_removes_its_slot() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let o = stack(d, "a", vec![remote("down", Some(1)), local("here")]);
    let probing = Arc::new(AtomicBool::new(false));
    let p = probing.clone();
    let r = create_pool_router(o, move |c| {
        Pool::new(c, Arc::new(AtomicBool::new(true)), p.clone())
    })
    .unwrap();
    r.start_walk();
    until(|| probing.load(Ordering::Acquire));
    assert_eq!(cloud::rows(d).len(), 1);
    r.release().unwrap();
    assert!(cloud::rows(d).is_empty());
}
#[test]
fn exec_begins_on_the_next_pool_and_reconciles_real_machine_pins() {
    let dir = tempdir().unwrap();
    let d = dir.path();
    let a = static_router(stack(d, "a", vec![local("first")]));
    a.wake();
    let o = stack(d, "b", vec![local("first"), remote("next", Some(1))]);
    let r = create_pool_router(o, |c| Pool::new(c, Arc::default(), Arc::default())).unwrap();
    assert!(
        matches!(r.exec_begin("t").unwrap(),ExecBeginOutcome::Refused(why) if why.to_string().contains("remote next cannot take the command: test open failed"))
    );
    let pool = r.remote().unwrap();
    assert!(pool.share.exec_tokens().is_empty());
    pool.share.exec_busy(&"stale".into());
    r.exec_reconcile(&Default::default());
    assert!(pool.share.exec_tokens().is_empty());
    assert!(matches!(r.exec_end("t"), ExecEndOutcome::None(_)));
    a.release().unwrap();
    r.release().unwrap();
}
#[test]
fn bound_machine_carries_slot_then_reclaims_only_that_pool_when_full() {
    for when in WhenFull::ALL {
        let dir = tempdir().unwrap();
        let d = dir.path();
        let mut pool = LanePool::legacy(&cloud::managed(d, "a").lane);
        pool.name = Some("vm".into());
        pool.max_leases = Some(1);
        let open = |id| {
            let mut o = stack(d, id, vec![RemotePool::Remote(Box::new(pool.clone()))]);
            o.stack.when_full = *when;
            o.lease_retry = Duration::from_millis(8);
            o.heartbeat = Duration::from_millis(10);
            o
        };
        let mut o = open("a");
        let (tx, rx) = mpsc::channel();
        o.on_bound = Arc::new(move || tx.send(()).unwrap());
        let r = create_pool_router(o, |c| Pool::new(c, Arc::default(), Arc::default())).unwrap();
        r.wake();
        let at = cloud::rows(d)[1].last_used_at;
        until(|| {
            let rows = cloud::rows(d);
            let beats: Vec<_> = rows
                .iter()
                .map(|m| m.lease.as_ref().unwrap().lease_seen_at)
                .collect();
            beats[0] > at && beats[0] == beats[1]
        });
        r.sleep_remote().unwrap();
        assert_eq!(cloud::rows(d).len(), 1);
        let other = create_pool_router(open("b"), |c| Pool::new(c, Arc::default(), Arc::default()))
            .unwrap();
        other.wake();
        let remote = r.remote().unwrap();
        assert!(remote.share.reach().is_err());
        let slot = &remote.context.slot;
        let full = slot.pool_full().unwrap().unwrap();
        assert_eq!(full.counts, "1/1");
        assert_eq!(
            slot.when_lost(WhenLost::Local) == WhenLost::Local,
            *when == WhenFull::Local
        );
        other.release().unwrap();
        if *when == WhenFull::Wait {
            rx.recv_timeout(Duration::from_secs(3)).unwrap()
        }
        assert!(slot.pool_full().unwrap().is_none());
        remote.share.reach().unwrap();
        r.release().unwrap();
        assert!(
            cloud::rows(d)
                .iter()
                .all(|m| !is_slot(m) && m.lease.is_none())
        );
    }
}
#[test]
fn expired_slots_wake_waiters_and_exit_cancels_their_next_look() {
    use squeal_remote::lease::LEASE_TTL_MS;
    let dir = tempdir().unwrap();
    let d = dir.path();
    let open = |id| {
        let mut o = stack(d, id, vec![local("here")]);
        o.room.daemon_live = Some(Arc::new(|_| Liveness::Unknown));
        o.lease_retry = Duration::from_millis(10);
        o
    };
    let mut owner = open("a");
    owner.room.now = Arc::new(|| 0);
    let a = static_router(owner);
    a.wake();
    let now = Arc::new(AtomicUsize::new(LEASE_TTL_MS as usize));
    let clock = now.clone();
    let mut waiter = open("b");
    waiter.room.now = Arc::new(move || clock.load(Ordering::Acquire) as i64);
    let b = static_router(waiter);
    b.wake();
    assert!(!b.bound());
    let mut cancelled = open("c");
    cancelled.room.now = Arc::new(|| 1);
    let c = static_router(cancelled);
    c.wake();
    assert!(!c.bound());
    c.release().unwrap();
    now.fetch_add(1, Ordering::Release);
    until(|| b.bound());
    a.release().unwrap();
    assert_eq!(cloud::rows(d)[0].worktree_id, "b");
    b.release().unwrap();
    assert!(cloud::rows(d).is_empty());
}
