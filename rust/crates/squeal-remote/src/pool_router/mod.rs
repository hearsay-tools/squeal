//! 026 D19-D23. The router binds once. A walk, lease retries and standalone
//! slot heartbeats share one worker; a full pool never blocks a caller on a lease.
mod dispatch;
mod options;
mod timer;
pub use options::*;
mod exec;
mod masked;
mod slot;
mod walk;
use crate::{
    connect::{Error, Result},
    dormant::{VerifiedReader, dormant_line, stack_dormant_machine},
    exec_host::ExecLanes,
    lease::{HEARTBEAT_MS, share::CarriedSlot},
    lease_wait::{LEASE_RETRY_MS, LeaseWatch, RoomContext},
    machine_share::{Log, ShareOptions, SharedMachine, SleepOutcome},
    pools::{LanePool, RemotePool, RemoteStack, WhenFull, pool_names},
    settings::{LaneStart, RemoteRunner},
    summary::{
        LaneReport, LaneState, REMOTE_POOL_TOPIC, REMOTE_SUMMARY_TOPIC, StackState,
        stack_summary_line,
    },
};
pub use dispatch::{AsyncMember, Dispatch, Routed};
pub use slot::{PoolFull, RouterSlot};
use squeal_worktree::WorktreeEnv;
use std::{
    io,
    sync::{
        Arc, Condvar, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

struct State<R: PoolRemote> {
    walking: bool,
    bound: bool,
    remote_bound: Option<Arc<AtomicBool>>,
    waiting: bool,
    pool: Option<String>,
    slot: Option<Arc<RouterSlot>>,
    remote: Option<Arc<R>>,
    entries: Vec<Weak<dyn dispatch::Entry<R>>>,
    line: String,
}
/// One read of the walk under the router's lock (032-431): whether a request
/// is admitted (`Walking`) is never pieced together from two separate reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WalkCut {
    Bound,
    Walking(String),
    /// Not walking and not bound: dormant, or a walk that ended with no pool.
    Unbound(String),
    Ended,
}
enum Wake {
    Walk,
    Retry,
    Exit,
}
struct Core<R: PoolRemote> {
    o: Arc<RouterOptions>,
    state: Mutex<State<R>>,
    settled: Condvar,
    exiting: Arc<AtomicBool>,
    wake: mpsc::Sender<Wake>,
    make: Box<dyn Fn(PoolContext) -> Result<Arc<R>> + Send + Sync>,
}
pub struct PoolRouter<R: PoolRemote> {
    core: Arc<Core<R>>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

pub fn create_pool_router<R: PoolRemote>(
    options: RouterOptions,
    make: impl Fn(PoolContext) -> Result<Arc<R>> + Send + Sync + 'static,
) -> io::Result<PoolRouter<R>> {
    let (wake, rx) = mpsc::channel();
    let eager = options.stack.start == LaneStart::Eager;
    let state = State {
        walking: false,
        bound: false,
        remote_bound: None,
        waiting: false,
        pool: None,
        slot: None,
        remote: None,
        entries: vec![],
        line: options.dormant.clone(),
    };
    let core = Arc::new(Core {
        o: Arc::new(options),
        state: Mutex::new(state),
        settled: Condvar::new(),
        exiting: Arc::default(),
        wake,
        make: Box::new(make),
    });
    let run = core.clone();
    let worker = thread::Builder::new()
        .name("pool-router".into())
        .spawn(move || run.run(rx))?;
    let router = PoolRouter {
        core,
        worker: Mutex::new(Some(worker)),
    };
    if !eager {
        (router.core.o.say)(&router.summary(), REMOTE_SUMMARY_TOPIC)
    }
    (router.core.o.say)("", REMOTE_POOL_TOPIC);
    if eager && !router.core.o.defer_start {
        router.start_walk()
    }
    Ok(router)
}
impl<R: PoolRemote> Core<R> {
    fn ended(&self) -> bool {
        self.exiting.load(Ordering::Acquire)
    }
    fn remote(&self) -> Option<Arc<R>> {
        let s = self.state.lock().unwrap();
        if s.bound { s.remote.clone() } else { None }
    }
    fn cut(&self, s: &State<R>) -> WalkCut {
        if self.ended() {
            WalkCut::Ended
        } else if s.bound {
            WalkCut::Bound
        } else if s.walking {
            WalkCut::Walking(s.line.clone())
        } else {
            WalkCut::Unbound(s.line.clone())
        }
    }
    fn settled(&self) {
        let state = self.state.lock().unwrap();
        drop(self.settled.wait_while(state, |s| s.walking).unwrap())
    }
    fn line(&self, state: StackState<'_>, passed: &[String]) -> String {
        stack_summary_line(
            state,
            &pool_names(&self.o.stack.pools),
            &passed.iter().map(String::as_str).collect::<Vec<_>>(),
        )
    }
    fn start(&self) -> bool {
        let mut s = self.state.lock().unwrap();
        if s.walking || s.bound || self.ended() {
            return false;
        }
        s.walking = true;
        s.waiting = false;
        s.line = self.line(StackState::Walking, &[]);
        let line = s.line.clone();
        drop(s);
        (self.o.say)(&line, REMOTE_SUMMARY_TOPIC);
        true
    }
}
impl<R: PoolRemote> PoolRouter<R> {
    pub fn summary(&self) -> String {
        self.core.state.lock().unwrap().line.clone()
    }
    pub fn bound_pool(&self) -> Option<String> {
        self.core.state.lock().unwrap().pool.clone()
    }
    pub fn bound(&self) -> bool {
        self.core.state.lock().unwrap().bound
    }
    pub fn remote(&self) -> Option<Arc<R>> {
        self.core.remote()
    }
    pub fn dormant(&self) -> bool {
        let s = self.core.state.lock().unwrap();
        !s.bound && (!s.walking || self.waits_for_lease()) && !self.core.ended()
    }
    pub fn waits_for_lease(&self) -> bool {
        self.core.o.stack.when_full == WhenFull::Wait
    }
    pub fn why(&self) -> Option<String> {
        self.dormant().then(|| self.summary())
    }
    pub fn cut(&self) -> WalkCut {
        self.core.cut(&self.core.state.lock().unwrap())
    }
    /// For a caller that may wait off the owner: the cut once no walk runs,
    /// or at exit, read under the lock the wait ended with (032-431).
    pub fn settled_cut(&self) -> WalkCut {
        let s = self.core.state.lock().unwrap();
        let s = self
            .core
            .settled
            .wait_while(s, |s| s.walking && !self.core.ended())
            .unwrap();
        self.core.cut(&s)
    }
    pub fn start_walk(&self) {
        if self.core.start() {
            let _ = self.core.wake.send(Wake::Walk);
        }
    }
    pub fn wake(&self) {
        self.start_walk();
        self.settled()
    }
    pub fn settled(&self) {
        self.core.settled()
    }
    pub fn reach_now(&self) {
        if let Some(remote) = self.remote() {
            remote.reach_now()
        }
    }
    pub fn begin_exit(&self) {
        if self.core.exiting.swap(true, Ordering::AcqRel) {
            return;
        }
        let s = self.core.state.lock().unwrap();
        // A `settled_cut` waiter wakes to `Ended`; the walk may still be in
        // its provider call, which exit does not interrupt.
        self.core.settled.notify_all();
        if let Some(slot) = &s.slot {
            slot.close()
        }
        let remote = s.remote.clone();
        drop(s);
        if let Some(remote) = remote {
            remote.begin_exit()
        }
    }
    pub fn release(&self) -> Result<()> {
        self.begin_exit();
        let mut worker = self.worker.lock().unwrap();
        if let Some(handle) = worker.take() {
            let _ = self.core.wake.send(Wake::Exit);
            handle.join().map_err(|_| "pool router failed")?;
        }
        Ok(())
    }
}
impl<R: PoolRemote> Drop for PoolRouter<R> {
    fn drop(&mut self) {
        self.begin_exit();
        let _ = self.core.wake.send(Wake::Exit);
    }
}

/// Both start and manual prunes re-read the named pool for each deletion claim.
pub fn prune_pools(
    env: Arc<WorktreeEnv>,
    options: crate::prune::PruneOptions<'_>,
    report: impl FnMut(&crate::provider::MachineRecord, &crate::prune::Outcome),
) -> io::Result<crate::prune::PruneResult> {
    crate::prune::prune_removed_worktrees(env, options, crate::providers::provider_arc, report)
}
