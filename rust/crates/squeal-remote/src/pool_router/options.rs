use super::*;
pub fn stack_label(stack: &RemoteStack) -> String {
    format!("stack {}", pool_names(&stack.pools))
}

pub type Say = Arc<dyn Fn(&str, &str) + Send + Sync>;
pub struct RouterOptions {
    pub room: RoomContext,
    pub key: String,
    pub worktree_id: String,
    pub stack: RemoteStack,
    pub allowed: Arc<dyn Fn() -> bool + Send + Sync>,
    /// Resolve live policy with `dormant::runners_used` at each walk.
    pub used: Arc<dyn Fn() -> Vec<RemoteRunner> + Send + Sync>,
    pub log: Log,
    /// Why a pool was passed that a walk really asked.
    pub failed: Log,
    pub say: Say,
    pub on_bound: Arc<dyn Fn() + Send + Sync>,
    pub heartbeat: Duration,
    pub lease_retry: Duration,
    pub defer_start: bool,
    pub(super) dormant: String,
}
impl RouterOptions {
    pub fn new(env: Arc<WorktreeEnv>, key: &str, stack: RemoteStack) -> Self {
        let worktree_id =
            squeal_store::layout::worktree_id_of_real_path(&env.root().to_string_lossy());
        let dormant = stack_summary_line(StackState::Dormant, &pool_names(&stack.pools), &[]);
        Self {
            room: RoomContext::new(env),
            key: key.into(),
            worktree_id,
            stack,
            allowed: Arc::new(|| true),
            used: Arc::new(|| vec![RemoteRunner::Vitest]),
            log: Arc::new(|_| {}),
            failed: Arc::new(|_| {}),
            say: Arc::new(|_, _| {}),
            on_bound: Arc::new(|| {}),
            heartbeat: Duration::from_millis(HEARTBEAT_MS as u64),
            lease_retry: Duration::from_millis(LEASE_RETRY_MS),
            defer_start: false,
            dormant,
        }
    }
    pub fn machine_records(&mut self, reader: &VerifiedReader<'_>) {
        if let Some(machine) = stack_dormant_machine(Some(reader), &self.key, &self.stack) {
            self.dormant = format!(
                "{} ({})",
                dormant_line("stack", Some(&machine)),
                pool_names(&self.stack.pools)
            );
        }
    }
}

/// Inputs to the single-pool lane factory. Failed attempts cannot publish a
/// summary after another attempt binds, even when both use the same provider.
pub struct PoolContext {
    pub lane: LanePool,
    pub slot: Arc<RouterSlot>,
    pub summary: Log,
    pub bound: Arc<AtomicBool>,
    pub exiting: Arc<AtomicBool>,
}
impl PoolContext {
    pub fn share_options(&self, node: &str) -> ShareOptions {
        let o = &self.slot.options;
        let mut s = ShareOptions::new(
            o.room.env.clone(),
            self.lane.lane.clone(),
            &o.key,
            &o.worktree_id,
            node,
        );
        s.pool = self.lane.name.clone();
        s.slot = Some(self.slot.clone());
        s.now = o.room.now.clone();
        s.daemon_live = o.room.daemon_live.clone();
        s.heartbeat = o.heartbeat;
        s.log = o.log.clone();
        s
    }
}
/// A daemon lane supplies its own first host if present. With none, reach
/// the machine and then check for a runner wrapped during that acquisition.
pub trait PoolRemote: Send + Sync + 'static {
    fn first_connect(&self) -> Option<LaneReport> {
        None
    }
    fn share(&self) -> &SharedMachine;
    fn connect_wakes(&self) {}
    fn summarize(&self) {}
    fn exec_lanes(&self) -> Option<&ExecLanes> {
        None
    }
    fn reach_now(&self) {}
    fn begin_exit(&self) {
        self.share().begin_exit()
    }
    fn release(&self) -> Result<()> {
        self.share().release()
    }
}
impl PoolRemote for SharedMachine {
    fn share(&self) -> &SharedMachine {
        self
    }
}
