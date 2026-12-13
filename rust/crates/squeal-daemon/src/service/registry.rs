//! The map lock serializes reservations and publication only. In particular a
//! retiring slot stays occupied while its caller waits *without* the lock.
use super::{Service, inputs, output};
use crate::{
    registration::{Exit, Handle},
    socket::{Refusal, Reply, Settings},
};
use squeal_json::{Value, object};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    io,
    path::Path,
    time::{Duration, Instant},
};
use supervise::Activity;

pub(super) const ROOTS: usize = 32;
const UNUSED: Duration = Duration::from_secs(600);
const EMPTY: Duration = Duration::from_secs(60);

enum Slot {
    Starting,
    Active {
        settings: Box<Settings>,
        handle: Handle,
        activity: Activity,
    },
    // Only the reserving caller can finish this transition.
    Retiring(Handle),
    // Timed out, failed, inactive or stopping. Only the supervisor can reap.
    Draining(Handle),
    Quarantined(Handle),
}
impl Slot {
    fn handle(&self) -> Option<&Handle> {
        match self {
            Self::Starting => None,
            Self::Active { handle, .. }
            | Self::Retiring(handle)
            | Self::Draining(handle)
            | Self::Quarantined(handle) => Some(handle),
        }
    }
}

#[derive(Default)]
pub(super) struct Registry {
    // Compare literal bytes. Path equality folds noncanonical spellings.
    roots: BTreeMap<OsString, Slot>,
    empty_since: Option<Instant>,
    pub stopping: bool,
    pub failed: bool,
    failures: i64,
    cleanup_failures: i64,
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
    pub fn active(&mut self, root: &Path, id: &str, end: Instant) -> Result<Handle, Refusal> {
        self.accepting(end)?;
        let slot = self
            .roots
            .get_mut(root.as_os_str())
            .ok_or(Refusal::NotRegistered)?;
        let Slot::Active {
            handle, activity, ..
        } = slot
        else {
            return Err(Refusal::Busy);
        };
        if id != handle.incarnation() {
            return Err(Refusal::Conflict);
        }
        activity.touch(Instant::now());
        Ok(handle.clone())
    }
    fn record(&mut self, exit: Exit) {
        self.failures += i64::from(exit.failed);
        self.cleanup_failures += i64::from(exit.cleanup_failed);
    }
    pub fn stop(&mut self) {
        self.stopping = true;
        for slot in self.roots.values_mut() {
            if let Some(h) = slot.handle() {
                h.stop()
            }
            if let Slot::Active { handle, .. } = slot {
                *slot = Slot::Draining(handle.clone())
            }
        }
    }
    pub fn drained(&self) -> bool {
        self.roots
            .values()
            .all(|slot| matches!(slot, Slot::Quarantined(_)))
    }
    pub fn observations(&self) -> (Vec<Value>, i64, i64) {
        let roots = self
            .roots
            .iter()
            .map(|(root,slot)| {
                let phase = match slot {
                    Slot::Starting => "starting",
                    Slot::Active { .. } => "active",
                    Slot::Retiring(_) | Slot::Draining(_) => "retiring",
                    Slot::Quarantined(_) => "quarantined",
                };
                let handle = slot.handle();
                let worktree = root.to_str().map(squeal_store::layout::worktree_id_of_real_path);
                object! {"worktree"=>worktree,"registration"=>handle.map(Handle::incarnation),"phase"=>phase,
                "observation"=>handle.and_then(|h|h.last().ok()).map(output::observation)}
            })
            .collect();
        (roots, self.failures, self.cleanup_failures)
    }
}

impl Service {
    pub(super) fn register(&self, s: Settings, expected: Option<String>, end: Instant) -> Reply {
        self.validate(&s)?;
        let root = s.root.as_os_str().to_owned();
        let old = {
            let mut r = self.registry.lock().unwrap();
            r.accepting(end)?;
            match r.roots.get_mut(&root) {
                Some(Slot::Active {
                    settings,
                    handle,
                    activity,
                }) => {
                    if expected
                        .as_ref()
                        .is_some_and(|id| id != handle.incarnation())
                    {
                        return Err(Refusal::Conflict);
                    }
                    if inputs::identical(settings, &s) {
                        if handle
                            .last()
                            .is_err_and(|e| e.kind() == io::ErrorKind::BrokenPipe)
                        {
                            return Err(Refusal::Unavailable);
                        }
                        activity.touch(Instant::now());
                        return Ok(object! {"registration"=>handle.incarnation()});
                    }
                    if expected.is_none() {
                        return Err(Refusal::Conflict);
                    }
                    let old = handle.clone();
                    r.accepting(end)?;
                    old.stop();
                    r.roots.insert(root.clone(), Slot::Retiring(old.clone()));
                    Some(old)
                }
                Some(_) => return Err(Refusal::Busy),
                None => {
                    if expected.is_some() {
                        return Err(Refusal::NotRegistered);
                    }
                    if r.roots.len() >= ROOTS {
                        return Err(Refusal::Busy);
                    }
                    r.empty_since = None;
                    r.roots.insert(root.clone(), Slot::Starting);
                    None
                }
            }
        };
        if let Some(h) = old {
            self.retire(&root, h, true, end)?;
        }
        // Validate again after a potentially slow retirement. Starting is an
        // exclusive reservation, also counted during shutdown.
        let started = (|| {
            self.validate(&s)?;
            self.registry.lock().unwrap().accepting(end)?;
            self.owners.start(s.clone()).map_err(|_| Refusal::Failed)
        })();
        let mut r = self.registry.lock().unwrap();
        let handle = match started {
            Ok(h) => h,
            Err(reason) => {
                r.roots.remove(&root);
                return Err(reason);
            }
        };
        let value = object! {"registration"=>handle.incarnation()};
        if r.stopping {
            handle.stop();
            r.roots.insert(root, Slot::Draining(handle));
            return Err(Refusal::Unavailable);
        }
        r.roots.insert(
            root,
            Slot::Active {
                settings: Box::new(s),
                handle,
                activity: Activity::new(),
            },
        );
        check(end)?;
        Ok(value)
    }
    pub(super) fn unregister(&self, root: &Path, id: &str, end: Instant) -> Reply {
        let key = root.as_os_str().to_owned();
        let h = {
            let mut r = self.registry.lock().unwrap();
            let h = r.active(root, id, end)?;
            h.stop();
            r.roots.insert(key.clone(), Slot::Retiring(h.clone()));
            h
        };
        self.retire(&key, h, false, end)
    }
    fn retire(&self, root: &OsString, h: Handle, replace: bool, end: Instant) -> Reply {
        let result = h.retire(end);
        let mut r = self.registry.lock().unwrap();
        let Ok(exit) = result else {
            // Even a timeout retains the handle. Only the supervisor, having
            // observed thread completion, can distinguish an unproven fence.
            r.roots.insert(root.clone(), Slot::Draining(h));
            return Err(Refusal::Unavailable);
        };
        r.record(exit);
        r.roots.remove(root);
        r.accepting(end)?;
        if replace {
            r.roots.insert(root.clone(), Slot::Starting);
        }
        Ok(
            object! {"registration"=>h.incarnation(),"failed"=>exit.failed,"cleanupFailed"=>exit.cleanup_failed},
        )
    }
}

#[path = "supervise.rs"]
mod supervise;
