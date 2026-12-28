//! The map lock serializes reservations and publication only. In particular a
//! retiring slot stays occupied while its caller waits *without* the lock.
use super::{
    Service,
    hooks::{self, Active, Binding, Engine},
    output,
};
use crate::{
    registration::{Exit, Handle},
    socket::{Refusal, Reply, Settings},
};
use squeal_json::{Value, object};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    io,
    ops::ControlFlow::{Break, Continue},
    path::Path,
    sync::{
        Arc, Condvar,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};
use supervise::Activity;
mod history;

pub(super) const ROOTS: usize = 32;
const UNUSED: Duration = Duration::from_secs(600);
const EMPTY: Duration = Duration::from_secs(60);

enum Slot {
    History {
        binding: Arc<Binding>,
        used: Instant,
    },
    // A replacement counts against both limits until the drain succeeds.
    ClosingHistory {
        starting: bool,
    },
    QuarantinedHistory(Arc<Binding>),
    Starting,
    Active {
        engine: Arc<Engine>,
        activity: Activity,
    },
    // Only the reserving caller can finish this transition.
    Retiring(Arc<Engine>),
    // Timed out, failed, inactive or stopping. Only the supervisor can reap.
    Draining(Arc<Engine>),
    Quarantined(Arc<Engine>),
}
impl Slot {
    fn history(&self) -> bool {
        matches!(
            self,
            Self::History { .. } | Self::ClosingHistory { .. } | Self::QuarantinedHistory(_)
        )
    }
    fn owner(&self) -> Option<&Arc<Engine>> {
        match self {
            Self::Starting
            | Self::History { .. }
            | Self::ClosingHistory { .. }
            | Self::QuarantinedHistory(_) => None,
            Self::Active { engine, .. }
            | Self::Retiring(engine)
            | Self::Draining(engine)
            | Self::Quarantined(engine) => Some(engine),
        }
    }
}

// Only closed error categories cross Stats, never raw messages, paths or settings.
#[derive(Clone, Default)]
struct Failures {
    count: i64,
    last: Option<String>,
}
impl Failures {
    fn add(&mut self, error: String) {
        self.count += 1;
        self.last = Some(error);
    }
    fn details(&self) -> Value {
        object! {"count"=>self.count,"lastError"=>self.last.as_deref()}
    }
}

#[derive(Clone, Default)]
pub(super) struct Cleanup {
    owner_temp: Failures,
    history_fence: Failures,
    consumer_expiry: Failures,
}
impl Cleanup {
    pub fn total(&self) -> i64 {
        self.owner_temp.count + self.history_fence.count + self.consumer_expiry.count
    }
    pub fn details(&self) -> Value {
        object! {
            "ownerTemp"=>self.owner_temp.details(),
            "historyFence"=>self.history_fence.details(),
            "consumerExpiry"=>self.consumer_expiry.details()
        }
    }
    fn history_fence(&mut self, error: &io::Error) {
        self.history_fence.add(format!("{:?}", error.kind()));
    }
}

/// What a long read of the cleaner gives way to, where it cannot take the lock.
#[derive(Default)]
pub(super) struct Way {
    pub stop: AtomicBool,
    pub edit: AtomicBool,
}

#[derive(Default)]
pub(super) struct Registry {
    // Compare literal bytes. Path equality folds noncanonical spellings.
    roots: BTreeMap<OsString, Slot>,
    empty_since: Option<Instant>,
    pub stopping: bool,
    /// Since when. The first request counts.
    pub stopped_at: Option<Instant>,
    pub way: Arc<Way>,
    pub changing: bool,
    // Present only during a supervisor change. A new reservation gets its
    // own notification so an unregister cannot queue behind the next one.
    expiry: Option<Arc<Condvar>>,
    pub failed: bool,
    failures: i64,
    cleanup: Cleanup,
    /// 032-369: roots of startup intents taken at Ready and not resolved
    /// yet. Stop-only evidence in Stats, at most `MAX_INTENTS`. Never a
    /// slot: it reserves nothing and refuses no registration.
    intents: std::collections::BTreeSet<OsString>,
}

pub(super) fn check(end: Instant) -> Result<(), Refusal> {
    if Instant::now() >= end {
        Err(Refusal::Unavailable)
    } else {
        Ok(())
    }
}
impl Registry {
    pub fn accepting(&self, end: Instant) -> Result<(), Refusal> {
        if self.stopping {
            return Err(Refusal::Unavailable);
        }
        check(end)
    }
    pub fn engine(&mut self, root: &Path, end: Instant) -> Result<Option<Arc<Engine>>, Refusal> {
        self.accepting(end)?;
        match self.roots.get_mut(root.as_os_str()) {
            None | Some(Slot::History { .. }) => Ok(None),
            Some(Slot::Active { engine, activity }) => {
                activity.touch(Instant::now());
                Ok(Some(engine.clone()))
            }
            Some(_) => Err(Refusal::Busy),
        }
    }
    pub fn active(&mut self, root: &Path, id: &str, end: Instant) -> Result<Arc<Engine>, Refusal> {
        let engine = self.engine(root, end)?.ok_or(Refusal::NotRegistered)?;
        if id != engine.handle.incarnation() {
            return Err(Refusal::Conflict);
        }
        Ok(engine)
    }
    // A background wait is still contact for ordinary expiry. It is not
    // use for the grace under pressure, even on repeated identity checks.
    pub(super) fn background(
        &mut self,
        root: &Path,
        id: &str,
        end: Instant,
    ) -> Result<Arc<Engine>, Refusal> {
        self.accepting(end)?;
        let engine = self.stop_target(root, id)?.clone();
        if let Some(Slot::Active { activity, .. }) = self.roots.get_mut(root.as_os_str()) {
            activity.contact(Instant::now());
        }
        Ok(engine)
    }
    // Unlike a client observation, even a successful pin here is not use.
    fn stop_target(&self, root: &Path, id: &str) -> Result<&Arc<Engine>, Refusal> {
        match self.roots.get(root.as_os_str()) {
            Some(Slot::Active { engine, .. }) if engine.handle.incarnation() == id => Ok(engine),
            Some(Slot::Active { .. }) => Err(Refusal::Conflict),
            None | Some(Slot::History { .. }) => Err(Refusal::NotRegistered),
            Some(_) => Err(Refusal::Busy),
        }
    }
    // A pin protects identity only. It reserves no slot across the wait.
    pub(super) fn reserve_stop(
        &mut self,
        root: &Path,
        id: &str,
        pinned: Option<&Arc<Engine>>,
        end: Instant,
    ) -> Result<Arc<Engine>, Refusal> {
        self.accepting(end)?;
        if self.changing {
            return Err(Refusal::Busy);
        }
        let engine = self.stop_target(root, id)?;
        if pinned.is_some_and(|old| !Arc::ptr_eq(old, engine)) {
            return Err(Refusal::Conflict);
        }
        let engine = engine.clone();
        engine.stop();
        self.roots
            .insert(root.into(), Slot::Retiring(engine.clone()));
        Ok(engine)
    }
    /// An engine that nobody stopped has no temporary folder (032-713).
    pub fn lost_temp(&self) -> bool {
        self.roots
            .values()
            .any(|slot| matches!(slot, Slot::Active { engine, .. } if engine.handle.lost_temp()))
    }
    pub fn begin_change(&mut self, end: Instant) -> Result<(), Refusal> {
        self.accepting(end)?;
        // A retiring root may still have accepted work in any side FIFO.
        if self.changing
            || self
                .roots
                .values()
                .any(|slot| !matches!(slot, Slot::Active { .. } | Slot::History { .. }))
        {
            return Err(Refusal::Busy);
        }
        self.changing = true;
        Ok(())
    }
    pub fn begin_expiry(&mut self, end: Instant) -> Result<(), Refusal> {
        self.begin_change(end)?;
        self.expiry = Some(Arc::default());
        Ok(())
    }
    #[cfg(test)]
    pub(super) fn expiry_has_waiter(&self) -> bool {
        self.expiry
            .as_ref()
            .is_some_and(|e| Arc::strong_count(e) > 1)
    }
    pub fn release_change(&mut self) {
        self.changing = false;
        if let Some(done) = self.expiry.take() {
            done.notify_all();
        }
    }
    pub fn fail(&mut self) {
        self.failed = true;
        self.stop();
    }
    fn record(&mut self, exit: Exit) {
        self.failures += i64::from(exit.failed);
        // Exit exposes only the temp cleanup bit, not the underlying io::Error.
        if exit.cleanup_failed {
            self.cleanup.owner_temp.add("TempCleanupFailed".into());
        }
    }
    pub fn record_expiry(&mut self, result: Result<(), Refusal>) {
        match result {
            // A concurrent transition wins. Take new evidence next time.
            Ok(()) | Err(Refusal::Busy | Refusal::Conflict | Refusal::NotRegistered) => (),
            Err(error) => self.cleanup.consumer_expiry.add(format!("{error:?}")),
        }
    }
    pub fn stop(&mut self) {
        self.stopping = true;
        self.stopped_at.get_or_insert_with(Instant::now);
        self.way.stop.store(true, Relaxed);
        if let Some(done) = &self.expiry {
            done.notify_all();
        }
        for slot in self.roots.values_mut() {
            if let Slot::History { binding, .. } | Slot::QuarantinedHistory(binding) = slot {
                binding.book.retire();
            }
            if let Some(h) = slot.owner() {
                h.stop()
            }
            if let Slot::Active { engine, .. } = slot {
                *slot = Slot::Draining(engine.clone())
            }
        }
    }
    pub fn drained(&self) -> bool {
        !self.changing
            && self
                .roots
                .values()
                .all(|slot| matches!(slot, Slot::Quarantined(_) | Slot::QuarantinedHistory(_)))
    }
    /// Publish the roots taken at Ready, under the same lock as the take.
    pub fn publish_intents<'a>(&mut self, roots: impl IntoIterator<Item = &'a std::ffi::OsStr>) {
        self.intents
            .extend(roots.into_iter().map(ToOwned::to_owned));
    }
    /// An intent resolved (any outcome): no longer evidence.
    pub fn settle_intent(&mut self, root: &std::ffi::OsStr) {
        self.intents.remove(root);
    }
    /// The pending intents' worktree ids, as Stats rows name worktrees.
    pub fn intent_ids(&self) -> Vec<Value> {
        self.intents
            .iter()
            .filter_map(|root| root.to_str())
            .map(|root| Value::from(squeal_store::layout::worktree_id_of_real_path(root)))
            .collect()
    }
    pub fn observations(&self) -> (Vec<Value>, i64, Cleanup) {
        let roots = self
            .roots
            .iter()
            .filter_map(|(root, slot)| {
                let phase = match slot {
                    Slot::History { .. } | Slot::ClosingHistory { starting: false } | Slot::QuarantinedHistory(_) => return None,
                    Slot::Starting | Slot::ClosingHistory { starting: true } => "starting",
                    Slot::Active { .. } => "active",
                    Slot::Retiring(_) | Slot::Draining(_) => "retiring",
                    Slot::Quarantined(_) => "quarantined",
                };
                let handle = slot.owner().map(|e| &e.handle);
                let worktree = root.to_str().map(squeal_store::layout::worktree_id_of_real_path);
                let (trace,pids)=handle.map(Handle::telemetry).unwrap_or((Value::Null,vec![]));
                Some(object! {"hostPids"=>pids,"trace"=>trace,"worktree"=>worktree,"registration"=>handle.map(Handle::incarnation),"phase"=>phase,
                "observation"=>handle.and_then(|h|h.last().ok()).map(output::observation)})
            })
            .collect();
        (roots, self.failures, self.cleanup.clone())
    }
}

impl Service {
    pub(super) fn register(&self, s: Settings, expected: Option<String>, end: Instant) -> Reply {
        self.validate(&s)?;
        let root = s.root.as_os_str().to_owned();
        let old = self.after_votes(&root, end, |r| {
            r.accepting(end)?;
            if r.changing {
                return Err(Refusal::Busy);
            }
            // A timed-out lifecycle ticket closes Owner. Never authorize
            // reuse even when that write was for an engine-less root.
            if self.lifecycle.closed() {
                return Err(Refusal::Unavailable);
            }
            match r.roots.get_mut(&root) {
                Some(Slot::Active { engine, activity }) => {
                    let handle = &engine.handle;
                    if expected
                        .as_ref()
                        .is_some_and(|id| id != handle.incarnation())
                    {
                        return Err(Refusal::Conflict);
                    }
                    if engine.settings == s {
                        if handle
                            .last()
                            .is_err_and(|e| e.kind() == io::ErrorKind::BrokenPipe)
                        {
                            return Err(Refusal::Unavailable);
                        }
                        activity.touch(Instant::now());
                        let id = handle.incarnation();
                        return Ok(Break(object! {"registration"=>id}));
                    }
                    if expected.is_none() {
                        return Err(Refusal::Conflict);
                    }
                    let old = engine.clone();
                    r.accepting(end)?;
                    old.stop();
                    r.roots.insert(root.clone(), Slot::Retiring(old.clone()));
                    Ok(Continue(Some(Active::Engine(old))))
                }
                Some(Slot::History { .. }) | None => {
                    r.reserve_start(&root, expected.clone()).map(Continue)
                }
                Some(_) => Err(Refusal::Busy),
            }
        })?;
        let old = match old {
            Continue(old) => old,
            Break(serving) => return Ok(serving),
        };

        match old {
            Some(Active::Engine(h)) => {
                self.retire(&root, h, true, end)?;
            }
            Some(Active::History(h)) => self.close_history(&root, h, Some(end))?,
            None => (),
        }
        self.start_reserved(root, s, end)
    }
    /// Finish a `Slot::Starting` reservation that this caller holds.
    pub(super) fn start_reserved(&self, root: OsString, s: Settings, end: Instant) -> Reply {
        // Validate again after a potentially slow retirement. Starting is an
        // exclusive reservation, also counted during shutdown.
        let started = (|| {
            self.validate(&s)?;
            self.registry.lock().unwrap().accepting(end)?;
            let at = hooks::now()?;
            let handle = self.owners.start(s.clone()).map_err(|_| Refusal::Failed)?;
            Ok(Arc::new(Engine::new(self, s, handle, at)))
        })();
        let mut r = self.registry.lock().unwrap();
        let engine = match started {
            Ok(h) => h,
            Err(reason) => {
                r.roots.remove(&root);
                return Err(reason);
            }
        };
        let value = object! {"registration"=>engine.handle.incarnation()};
        if r.stopping {
            engine.stop();
            r.roots.insert(root, Slot::Draining(engine));
            return Err(Refusal::Unavailable);
        }
        r.roots.insert(
            root,
            Slot::Active {
                engine,
                activity: Activity::new(),
            },
        );
        check(end)?;
        Ok(value)
    }
    pub(super) fn unregister(&self, root: &Path, id: &str, end: Instant) -> Reply {
        let h = {
            let mut r = self.registry.lock().unwrap();
            let pinned = if r.changing {
                let done = r.expiry.clone().ok_or(Refusal::Busy)?;
                // The dead-checkout sweep sends the same RPC under checkouts.lock.
                // Never add a wait there, even for an explicit stop --at.
                if root.starts_with(self.scratch.common_dir().join("squeal/checkouts")) {
                    return Err(Refusal::Busy);
                }
                r.accepting(end)?;
                // All other pins keep the original fail-fast refusal.
                let target = r.stop_target(root, id).map_err(|_| Refusal::Busy)?.clone();
                let until = end.min(Instant::now() + Duration::from_secs(1));
                let left = until.saturating_duration_since(Instant::now());
                r = done
                    .wait_timeout_while(r, left, |r| {
                        !r.stopping && r.expiry.as_ref().is_some_and(|e| Arc::ptr_eq(e, &done))
                    })
                    .unwrap()
                    .0;
                r.accepting(end)?;
                if Instant::now() >= until {
                    return Err(Refusal::Busy);
                }
                Some(target)
            } else {
                None
            };
            if self.lifecycle.closed() {
                return Err(Refusal::Unavailable);
            }
            r.reserve_stop(root, id, pinned.as_ref(), end)?
        };
        self.retire(&root.into(), h, false, end)
    }
    fn retire(&self, root: &OsString, h: Arc<Engine>, replace: bool, end: Instant) -> Reply {
        let result = h.handle.retire(end);
        let fenced = result.is_err() || h.book.fence().is_ok();
        let mut r = self.registry.lock().unwrap();
        let Ok(exit) = result else {
            // Even a timeout retains the handle. Only the supervisor, having
            // observed thread completion, can distinguish an unproven fence.
            r.roots.insert(root.clone(), Slot::Draining(h));
            return Err(Refusal::Unavailable);
        };
        if !fenced {
            r.roots.insert(root.clone(), Slot::Quarantined(h));
            r.fail();
            return Err(Refusal::Unavailable);
        }
        r.record(exit);
        r.roots.remove(root);
        r.accepting(end)?;
        if replace {
            r.roots.insert(root.clone(), Slot::Starting);
        } else if self.scratch.is_live() && r.roots.is_empty() {
            // Public stop retires the last root and its clone atomically.
            // A client-side Stats then Shutdown could stop a new sibling.
            r.stop();
        }
        Ok(
            object! {"registration"=>h.handle.incarnation(),"failed"=>exit.failed,"cleanupFailed"=>exit.cleanup_failed},
        )
    }
}

#[path = "supervise.rs"]
mod supervise;

#[cfg(test)]
#[test]
fn cleanup_failures_keep_site_and_last_error_without_counting_contention() {
    let mut r = Registry::default();
    r.record(Exit {
        failed: true,
        cleanup_failed: false,
    });
    for race in [Refusal::Busy, Refusal::Conflict, Refusal::NotRegistered] {
        r.record_expiry(Err(race));
    }
    assert_eq!(r.cleanup.total(), 0);
    r.record(Exit {
        failed: false,
        cleanup_failed: true,
    });
    r.cleanup.history_fence(&io::ErrorKind::BrokenPipe.into());
    r.record_expiry(Err(Refusal::Failed));
    r.record_expiry(Err(Refusal::Unavailable));
    let (_, failures, cleanup) = r.observations();
    assert_eq!(failures, 1);
    assert_eq!(cleanup.total(), 4);
    assert_eq!(
        cleanup.details(),
        object! {
            "ownerTemp"=>object!{"count"=>1, "lastError"=>"TempCleanupFailed"},
            "historyFence"=>object!{"count"=>1, "lastError"=>"BrokenPipe"},
            "consumerExpiry"=>object!{"count"=>2, "lastError"=>"Unavailable"}
        }
    );
}
