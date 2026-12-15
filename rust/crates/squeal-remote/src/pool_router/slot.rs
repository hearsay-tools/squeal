//! The slot has two possible heartbeat owners. Serialize claims, independent
//! renewals and exit so a write cannot land after release.
use super::*;
use crate::{
    lease::{LeaseOwner, SlotClaim, SlotClaimant, SlotKey, share::CarriedSlot},
    lease_wait::pool_has_room,
    pools::max_leases_of,
    prune::registry_path,
    registry::Registry,
    settings::WhenLost,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolFull {
    pub pool: String,
    pub counts: String,
    pub when_full: WhenFull,
}
#[derive(Default)]
struct SlotState {
    cap: Option<usize>,
    held: Option<String>,
    lease: Option<String>,
    full: Option<String>,
}
pub struct RouterSlot {
    pub(super) name: String,
    pub(super) options: Arc<RouterOptions>,
    loaded: Option<usize>,
    state: Mutex<SlotState>,
    closed: AtomicBool,
    carried: AtomicBool,
    waiting: AtomicBool,
    wake: mpsc::Sender<Wake>,
}
impl RouterSlot {
    pub(super) fn new(
        name: &str,
        loaded: Option<usize>,
        options: Arc<RouterOptions>,
        wake: mpsc::Sender<Wake>,
    ) -> Arc<Self> {
        Arc::new(Self {
            name: name.into(),
            loaded,
            options,
            state: Mutex::default(),
            closed: AtomicBool::new(false),
            carried: AtomicBool::new(false),
            waiting: AtomicBool::new(false),
            wake,
        })
    }
    fn owner(&self) -> LeaseOwner<'_> {
        LeaseOwner {
            worktree_id: &self.options.worktree_id,
            scope: &self.options.room.scope,
        }
    }
    pub fn lease_text(&self) -> Option<String> {
        self.state.lock().unwrap().lease.clone()
    }
    pub(super) fn cap(&self) -> Option<usize> {
        self.state.lock().unwrap().cap
    }
    pub fn counts(&self) -> Option<String> {
        self.state.lock().unwrap().full.clone()
    }
    pub fn when_lost(&self, default: WhenLost) -> WhenLost {
        if self.counts().is_none() {
            default
        } else if self.options.stack.when_full == WhenFull::Local {
            WhenLost::Local
        } else {
            WhenLost::NotRun
        }
    }
    pub fn pool_full(&self) -> io::Result<Option<PoolFull>> {
        if self.claim(None)? {
            return Ok(None);
        }
        let Some(counts) = self.counts() else {
            return Ok(None);
        };
        let when_full = self.options.stack.when_full;
        if when_full == WhenFull::Wait && !self.waiting.swap(true, Ordering::AcqRel) {
            let _ = self.wake.send(Wake::Retry);
        }
        Ok(Some(PoolFull {
            pool: self.name.clone(),
            counts,
            when_full,
        }))
    }
    fn claim_locked(&self, s: &mut SlotState, cancel: Option<&AtomicBool>) -> io::Result<bool> {
        if self.closed.load(Ordering::Acquire) {
            return Err(io::Error::other(format!(
                "pool {}: the daemon's exit began; no slot is claimed",
                self.name
            )));
        }
        if s.held.is_some() {
            return Ok(true);
        }
        let o = &self.options;
        let env = &o.room.env;
        let path = registry_path(env);
        let db = Registry::new(&path).cancellable(cancel.unwrap_or(&self.closed));
        let mut cap = None;
        let claimant = SlotClaimant::new(&self.name, &o.key, &o.worktree_id, env.root());
        let result = o.room.with_clock(|clock| {
            db.claim_slot(claimant, clock, || {
                cap = max_leases_of(env, &self.name, self.loaded);
                cap
            })
        })?;
        *s = SlotState::default();
        s.cap = cap;
        match result {
            SlotClaim::Uncapped => {}
            SlotClaim::Held(record) => {
                s.held = Some(record.id.to_string());
                s.lease = cap
                    .map(|max| format!("{} of {max}", record.slot_index.unwrap_or_default() + 1.));
            }
            SlotClaim::Full { leased, max_leases } => {
                s.full = Some(format!("{leased}/{max_leases}"))
            }
        }
        Ok(s.full.is_none())
    }
    pub(super) fn beat(&self) -> io::Result<()> {
        let mut s = self.state.lock().unwrap();
        if self.closed.load(Ordering::Acquire) || self.carried.load(Ordering::Acquire) {
            return Ok(());
        }
        let Some(id) = &s.held else { return Ok(()) };
        let room = &self.options.room;
        if !Registry::new(&registry_path(&room.env))
            .cancellable(&self.closed)
            .renew_slot(SlotKey(id), self.owner(), (room.now)())?
        {
            *s = SlotState::default();
            if !self.claim_locked(&mut s, None)? {
                drop(s);
                (self.options.log)(&format!(
                    "pool {}: its slot was gone and the pool is full; held without one",
                    self.name
                ));
            }
        }
        Ok(())
    }
    pub(super) fn waiting(&self) -> bool {
        self.waiting.load(Ordering::Acquire)
    }
    pub(super) fn retry(&self) -> io::Result<bool> {
        if self.held().is_some() {
            self.waiting.store(false, Ordering::Release);
            return Ok(false);
        }
        if !pool_has_room(&self.options.room, &self.name, self.loaded) || !self.claim(None)? {
            return Ok(false);
        }
        self.waiting.store(false, Ordering::Release);
        Ok(!self.closed.load(Ordering::Acquire))
    }
    pub(super) fn close(&self) {
        self.closed.store(true, Ordering::Release)
    }
    pub(super) fn release(&self) {
        self.close();
        let held = std::mem::take(&mut *self.state.lock().unwrap()).held;
        if let Some(id) = held
            && let Err(e) = Registry::new(&registry_path(&self.options.room.env))
                .release_slot(SlotKey(&id), self.owner())
        {
            (self.options.log)(&format!("pool {}: slot not released: {e}", self.name));
        }
    }
}
impl CarriedSlot for RouterSlot {
    fn held(&self) -> Option<String> {
        self.state.lock().unwrap().held.clone()
    }
    fn claim(&self, cancel: Option<&AtomicBool>) -> io::Result<bool> {
        self.claim_locked(&mut self.state.lock().unwrap(), cancel)
    }
    fn forget(&self) {
        *self.state.lock().unwrap() = SlotState::default()
    }
    fn carry(&self, on: bool) {
        self.carried.store(on, Ordering::Release)
    }
}
