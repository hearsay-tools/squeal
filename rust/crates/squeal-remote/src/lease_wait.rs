//! 026 D21.3. Only a locked claim decides. Waiting stacks make cheap, unlocked
//! observations on their router worker, never on a runner or exec caller.
use crate::{
    lease::{LeaseClock, recorded_daemon_liveness, slots_of},
    machine_share::{Clock, Live, now_ms},
    pools::max_leases_of,
    presence::machine_scope,
    prune::registry_path,
    registry::Registry,
};
use squeal_worktree::WorktreeEnv;
use std::{collections::HashMap, sync::Arc};

pub const LEASE_RETRY_MS: u64 = 5000;
pub const UNAVAILABLE_RETRY_MS: i64 = 60_000;

#[derive(Clone)]
pub struct RoomContext {
    pub env: Arc<WorktreeEnv>,
    pub scope: String,
    pub now: Clock,
    pub daemon_live: Option<Live>,
}
impl RoomContext {
    pub fn new(env: Arc<WorktreeEnv>) -> Self {
        Self {
            env,
            scope: machine_scope().into(),
            now: Arc::new(now_ms),
            daemon_live: None,
        }
    }
    pub(crate) fn with_clock<T>(&self, f: impl FnOnce(LeaseClock<'_>) -> T) -> T {
        let now = (self.now)();
        let live = |root: &std::path::Path| recorded_daemon_liveness(root, now);
        f(LeaseClock {
            now,
            here: &self.scope,
            daemon_live: match &self.daemon_live {
                Some(probe) => &**probe,
                None => &live,
            },
        })
    }
}

pub fn pool_has_room(context: &RoomContext, pool: &str, loaded: Option<usize>) -> bool {
    let Some(cap) = max_leases_of(&context.env, pool, loaded) else {
        return true;
    };
    let rows = Registry::new(&registry_path(&context.env)).read();
    rows.problem.is_none()
        && context.with_clock(|clock| slots_of(&rows.machines, pool, clock).len() < cap)
}

enum Waited {
    Full(Option<usize>),
    Unavailable,
}
pub struct LeaseWatch {
    context: RoomContext,
    waited: Vec<(String, Waited)>,
    tried_at: HashMap<String, i64>,
}
impl LeaseWatch {
    pub fn new(context: RoomContext) -> Self {
        Self {
            context,
            waited: vec![],
            tried_at: HashMap::new(),
        }
    }
    pub fn reset(&mut self) {
        self.waited.clear()
    }
    pub fn full(&mut self, pool: &str, cap: Option<usize>) {
        self.waited.push((pool.into(), Waited::Full(cap)))
    }
    pub fn unavailable(&mut self, pool: &str, tried: bool) {
        self.waited.push((pool.into(), Waited::Unavailable));
        if tried {
            self.tried_at.insert(pool.into(), (self.context.now)());
        }
    }
    pub fn resting(&self, pool: &str) -> bool {
        self.tried_at
            .get(pool)
            .is_some_and(|at| (self.context.now)().saturating_sub(*at) < UNAVAILABLE_RETRY_MS)
    }
    pub fn room(&self) -> bool {
        self.waited.iter().any(|(name, state)| match state {
            Waited::Full(cap) => pool_has_room(&self.context, name, *cap),
            Waited::Unavailable => !self.resting(name),
        })
    }
}
