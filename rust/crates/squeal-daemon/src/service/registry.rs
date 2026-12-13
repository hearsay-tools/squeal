//! The map lock serializes reservations and publication only. In particular a
//! retiring slot stays occupied while its caller waits *without* the lock.
use super::{Service, output};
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

pub(super) const ROOTS: usize = 32;
const UNUSED: Duration = Duration::from_secs(600);
const EMPTY: Duration = Duration::from_secs(60);

enum Slot {
    Starting,
    Active {
        settings: Box<Settings>,
        handle: Handle,
        used: Instant,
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
        let Slot::Active { handle, used, .. } = slot else {
            return Err(Refusal::Busy);
        };
        if id != handle.incarnation() {
            return Err(Refusal::Conflict);
        }
        *used = Instant::now();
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
            .values()
            .map(|slot| {
                let phase = match slot {
                    Slot::Starting => "starting",
                    Slot::Active { .. } => "active",
                    Slot::Retiring(_) | Slot::Draining(_) => "retiring",
                    Slot::Quarantined(_) => "quarantined",
                };
                let handle = slot.handle();
                object! {"registration"=>handle.map(Handle::incarnation),"phase"=>phase,
                "observation"=>handle.and_then(|h|h.last().ok()).map(output::observation)}
            })
            .collect();
        (roots, self.failures, self.cleanup_failures)
    }
    fn candidates(&mut self, now: Instant) -> Vec<(OsString, Handle, bool)> {
        if self.roots.is_empty()
            && now.duration_since(*self.empty_since.get_or_insert(now)) >= EMPTY
        {
            self.stop()
        }
        self.roots
            .iter()
            .filter_map(|(root, slot)| match slot {
                Slot::Active { used, handle, .. } => Some((
                    root.clone(),
                    handle.clone(),
                    now.duration_since(*used) >= UNUSED,
                )),
                Slot::Draining(h) => Some((root.clone(), h.clone(), true)),
                _ => None,
            })
            .collect()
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
                    used,
                }) => {
                    if expected
                        .as_ref()
                        .is_some_and(|id| id != handle.incarnation())
                    {
                        return Err(Refusal::Conflict);
                    }
                    if **settings == s {
                        if handle
                            .last()
                            .is_err_and(|e| e.kind() == io::ErrorKind::BrokenPipe)
                        {
                            return Err(Refusal::Unavailable);
                        }
                        *used = Instant::now();
                        return Ok(object! {"registration"=>handle.incarnation()});
                    }
                    if expected.is_none() {
                        return Err(Refusal::Conflict);
                    }
                    let old = handle.clone();
                    r.accepting(end)?;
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
                used: Instant::now(),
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
    /// Sole supervisor. Never join, poll a join handle or wait under the map lock.
    pub(super) fn tick(&self, now: Instant) {
        let candidates = self.registry.lock().unwrap().candidates(now);
        for (root, h, expired) in candidates {
            let done = h.finished();
            if !done && !expired {
                continue;
            }
            {
                let mut r = self.registry.lock().unwrap();
                let Some(slot) = r.roots.get_mut(&root) else {
                    continue;
                };
                if slot
                    .handle()
                    .is_none_or(|current| current.incarnation() != h.incarnation())
                {
                    continue;
                }
                match slot {
                    Slot::Active { used, .. }
                        if done || now.saturating_duration_since(*used) >= UNUSED =>
                    {
                        h.stop();
                        *slot = Slot::Draining(h.clone());
                    }
                    Slot::Draining(_) => (),
                    _ => continue,
                }
            }
            if done {
                let exit = h.retire(Instant::now() + Duration::from_secs(1));
                let mut r = self.registry.lock().unwrap();
                match exit {
                    Ok(exit) => {
                        r.record(exit);
                        r.roots.remove(&root);
                    }
                    Err(_) => {
                        r.roots.insert(root, Slot::Quarantined(h));
                        r.failed = true;
                        r.stop();
                    }
                }
            }
        }
    }
}
