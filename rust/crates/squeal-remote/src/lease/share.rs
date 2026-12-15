//! One heartbeat worker per held share. Stopping cancels a lock wait and joins the old
//! worker before a new hold can start, so an earlier answer cannot confirm a later hold.
use super::{Claimant, KeepCap, LeaseClock, LeaseOwner, Liveness, MachineKey, Release, SlotKey};
pub use super::{acquired::*, evicted::*};
use crate::{
    provider::{MachineRecord, MachineStatus},
    registry::Registry,
};
use squeal_json::JsString;
use std::{
    io,
    path::Path,
    sync::{
        Arc,
        atomic::{
            AtomicBool, AtomicI64,
            Ordering::{Acquire, Release as Publish},
        },
        mpsc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

/// The router owns the slot. The share carries its heartbeat only while it holds a machine.
pub trait CarriedSlot: Send + Sync {
    fn held(&self) -> Option<String>;
    fn claim(&self, cancelled: Option<&AtomicBool>) -> io::Result<bool>;
    fn forget(&self);
    fn carry(&self, on: bool);
}
#[derive(Debug, PartialEq, Eq)]
pub enum ShareEvent {
    SlotLost,
    Lost(JsString),
    Log(String),
}
pub struct ShareOptions<'a> {
    pub registry: Registry<'a>,
    pub claimant: Claimant<'a>,
    pub scope: &'a str,
    pub cap: KeepCap,
    pub daemon_live: &'a (dyn Fn(&Path) -> Liveness + Sync),
    pub heartbeat: Duration,
    pub now: Arc<dyn Fn() -> i64 + Send + Sync>,
    pub slot: Option<Arc<dyn CarriedSlot>>,
    /// A non-blocking notification sink. Runs on the heartbeat worker.
    pub notify: Arc<dyn Fn(ShareEvent) + Send + Sync>,
}
struct Hold {
    id: JsString,
    seen: Arc<AtomicI64>,
    stopped: Arc<AtomicBool>,
    end: mpsc::Sender<()>,
    worker: JoinHandle<()>,
}
pub struct ShareLease<'a> {
    options: ShareOptions<'a>,
    hold: Option<Hold>,
}
impl<'a> ShareLease<'a> {
    pub fn new(options: ShareOptions<'a>) -> Self {
        Self {
            options,
            hold: None,
        }
    }
    pub fn held(&self) -> Option<&JsString> {
        self.hold
            .as_ref()
            .filter(|h| !h.stopped.load(Acquire))
            .map(|h| &h.id)
    }
    pub fn holds(&self, id: &JsString) -> bool {
        self.held() == Some(id)
    }
    pub fn confirmed(&self, id: &JsString) -> bool {
        self.holds(id)
            && self.hold.as_ref().is_some_and(|h| {
                let age = (self.options.now)()
                    .saturating_sub(h.seen.load(Acquire))
                    .max(0);
                Duration::from_millis(age as u64) <= self.options.heartbeat
            })
    }
    fn clock(&self) -> LeaseClock<'_> {
        LeaseClock {
            now: (self.options.now)(),
            here: self.options.scope,
            daemon_live: self.options.daemon_live,
        }
    }
    pub fn claim(&mut self) -> io::Result<Option<MachineRecord>> {
        let clock = self.clock();
        let at = clock.now;
        let claimed = self
            .options
            .registry
            .claim_lease(self.options.claimant, clock)?;
        if let Some(record) = &claimed {
            self.start(&record.id, at)?;
        } else {
            self.drop_hold();
        }
        Ok(claimed)
    }
    pub fn hold(&mut self, id: &JsString) -> io::Result<()> {
        self.start(id, (self.options.now)())
    }
    fn start(&mut self, id: &JsString, at: i64) -> io::Result<()> {
        self.drop_hold();
        let options = &self.options;
        let path = options.registry.path.to_owned();
        let provider = options.claimant.group.provider.to_owned();
        let worktree_id = options.claimant.worktree_id.to_owned();
        let scope = options.scope.to_owned();
        let heartbeat = options.heartbeat.max(Duration::from_millis(1));
        let now = options.now.clone();
        let slot = options.slot.clone();
        let notify = options.notify.clone();
        let (end, rx) = mpsc::channel();
        let seen = Arc::new(AtomicI64::new(at));
        let stopped = Arc::new(AtomicBool::new(false));
        let confirmed = seen.clone();
        let cancel = stopped.clone();
        let machine = id.to_owned();
        let worker = thread::Builder::new()
            .name("lease-heartbeat".into())
            .spawn(move || {
                let key = MachineKey {
                    provider: &provider,
                    id: &machine,
                };
                let owner = LeaseOwner {
                    worktree_id: &worktree_id,
                    scope: &scope,
                };
                let db = Registry::new(&path).cancellable(&cancel);
                while let Err(mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(heartbeat) {
                    let at = now();
                    let carried = slot.as_ref().and_then(|s| s.held());
                    let result = db.renew_lease(key, owner, at, carried.as_deref().map(SlotKey));
                    if db.aborted() {
                        break;
                    }
                    let renewal = match result {
                        Ok(r) => r,
                        Err(e) => {
                            notify(ShareEvent::Log(format!(
                                "remote machine {machine}: lease not renewed: {e}"
                            )));
                            continue;
                        }
                    };
                    if !renewal.slot
                        && let Some(s) = &slot
                    {
                        s.forget();
                        notify(ShareEvent::SlotLost);
                    }
                    if !renewal.machine {
                        cancel.store(true, Publish);
                        if let Some(s) = &slot {
                            s.carry(false);
                        }
                        notify(ShareEvent::Lost(machine.clone()));
                        break;
                    }
                    confirmed.store(at, Publish);
                }
            })?;
        self.hold = Some(Hold {
            id: id.into(),
            seen,
            stopped,
            end,
            worker,
        });
        if let Some(slot) = &options.slot {
            slot.carry(true);
        }
        Ok(())
    }
    pub fn drop_hold(&mut self) {
        if let Some(h) = self.hold.take() {
            h.stopped.store(true, Publish);
            drop(h.end);
            if h.worker.join().is_err() {
                (self.options.notify)(ShareEvent::Log(format!(
                    "remote machine {}: lease heartbeat worker failed",
                    h.id
                )));
            }
        }
        if let Some(slot) = &self.options.slot {
            slot.carry(false);
        }
    }
    pub fn claim_removal(&mut self, id: &JsString) -> io::Result<Option<MachineRecord>> {
        self.drop_hold();
        let o = &self.options;
        let owner = LeaseOwner {
            worktree_id: o.claimant.worktree_id,
            scope: o.scope,
        };
        let key = MachineKey {
            provider: o.claimant.group.provider,
            id,
        };
        o.registry.change(|rows| {
            let m = rows.iter_mut().find(|m| key.matches(m))?;
            if m.status == MachineStatus::Deleting
                || !(owner.owns(m) || m.lease.is_none() && m.last_worktree_id == owner.worktree_id)
            {
                return None;
            }
            m.lease = None;
            m.status = MachineStatus::Deleting;
            Some(m.clone())
        })
    }
    pub fn release(&mut self, id: &JsString, status: Release) -> io::Result<Vec<MachineRecord>> {
        self.drop_hold();
        let o = &self.options;
        let slot = o.slot.as_ref().and_then(|s| s.held());
        let key = MachineKey {
            provider: o.claimant.group.provider,
            id,
        };
        let result = o.registry.release_lease(
            key,
            o.claimant.worktree_id,
            self.clock(),
            status,
            o.cap,
            slot.as_deref().map(SlotKey),
        )?;
        if slot.is_some()
            && let Some(s) = &o.slot
        {
            s.forget();
        }
        Ok(result.evicted)
    }
}
impl Drop for ShareLease<'_> {
    fn drop(&mut self) {
        self.drop_hold();
    }
}
