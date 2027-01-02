//! One supervisor polls completion and inactivity. A caller that times out
//! transfers the retiring handle to this path, never to a replacement.
use super::*;
use crate::registration::Observation;
use squeal_hooks::WaitId;
use std::os::unix::net::UnixStream;

// A client that vanished before startup or with a persistently unhealthy
// engine cannot keep a clone forever. Never interrupt a run or write here.
const STUCK: Duration = Duration::from_secs(1800);

pub(super) struct Activity {
    since: Instant,
    used: Instant,
    progress: Option<(i64, u64, u64)>,
    /// A session is registered in the worktree, at the last look.
    pub(super) held: bool,
}
impl Activity {
    pub(super) fn new() -> Self {
        Self {
            since: Instant::now(),
            used: Instant::now(),
            progress: None,
            held: false,
        }
    }
    pub(super) fn touch(&mut self, now: Instant) {
        self.used = self.used.max(now);
        self.contact(now)
    }
    pub(super) fn contact(&mut self, now: Instant) {
        self.since = self.since.max(now)
    }

    fn expired(&mut self, now: Instant, last: Option<Observation>) -> bool {
        let Some(o) = last else {
            return now.duration_since(self.since) >= STUCK;
        };
        let progress = (o.revision, o.events, o.notifications);
        if self.progress.replace(progress) != Some(progress) || o.running || o.executing {
            self.touch(now);
        }
        // A quiet owner's periodic no-op write defers expiry, but does not
        // buy another ten minutes merely for acknowledging the same inputs.
        if o.pending || o.running || o.executing {
            return false;
        }
        let healthy = o.ready && o.quiet && !o.problem && !o.conflict;
        // As with the TS daemon: a session has its results at once after any
        // pause (032-680). An engine that is stuck still goes.
        if healthy && self.held {
            self.since = self.since.max(now);
        }
        now.duration_since(self.since) >= if healthy { UNUSED } else { STUCK }
    }
}

impl Registry {
    /// Whether a session is registered in the worktree of this engine.
    pub(in crate::service) fn hold(&mut self, of: &Arc<Engine>, held: bool) {
        if let Some(Slot::Active { engine, activity }) =
            self.roots.get_mut(of.settings.root.as_os_str())
            && Arc::ptr_eq(engine, of)
        {
            activity.held = held;
        }
    }

    pub(in crate::service) fn knows(&self, root: &std::ffi::OsStr) -> bool {
        self.roots.contains_key(root) || self.intents.contains(root)
    }

    /// No worktree starts, ends, has an edit to look at or runs a test.
    pub(in crate::service) fn rests(&self) -> bool {
        let still = |o: Observation| !(o.pending || o.running || o.executing);
        !self.changing
            && self.roots.values().all(|slot| match slot {
                Slot::History { .. } => true,
                Slot::Active { engine, .. } => engine.handle.last().is_ok_and(still),
                _ => false,
            })
    }

    /// The caller that first learns the active registration owns the same
    /// grace as a pinned call. No eviction between discovery and the hook.
    pub(in crate::service) fn locate(&mut self, root: &Path) {
        if let Some(Slot::Active { activity, .. }) = self.roots.get_mut(root.as_os_str()) {
            activity.used = Instant::now();
        }
    }

    /// On pressure give up one watch, through the ordinary idle drain. Do
    /// not count a supervisor's session check as use. A short grace covers
    /// the gaps between a hook's calls and a returning owner's first steps.
    pub(super) fn make_room(&mut self) {
        const GRACE: Duration = Duration::from_millis(500);
        let mut possible = vec![];
        for slot in self.roots.values_mut() {
            match slot {
                Slot::Draining(_) | Slot::Retiring(_) => return,
                Slot::Active { activity, .. } if activity.used.elapsed() >= GRACE => {
                    possible.push((activity.used, slot));
                }
                _ => (),
            }
        }
        possible.sort_by_key(|(used, _)| *used);
        for (_, slot) in possible {
            let Slot::Active { engine, .. } = slot else {
                continue;
            };
            // No call has the owner, and no new one can pin it under this lock.
            if Arc::strong_count(engine) != 1 || engine.answering() {
                continue;
            }
            match engine.handle.take_rest() {
                None => continue,
                Some(false) => return,
                Some(true) => {
                    engine.stop();
                    *slot = Slot::Draining(engine.clone());
                    return;
                }
            }
        }
    }

    fn candidates(&mut self, now: Instant) -> Vec<(OsString, Arc<Engine>)> {
        if self.changing {
            return vec![];
        }
        if self.roots.is_empty()
            && self.intents.is_empty()
            && now.duration_since(*self.empty_since.get_or_insert(now)) >= EMPTY
        {
            self.stop()
        }
        self.roots
            .iter()
            .filter_map(|(root, slot)| match slot {
                Slot::Active { engine, .. } | Slot::Draining(engine) => {
                    Some((root.clone(), engine.clone()))
                }
                _ => None,
            })
            .collect()
    }
}
impl Service {
    /// A line that is not kept is closed by this return.
    pub(in crate::service) fn hold(&self, root: &Path, id: &str, wait: &WaitId, line: UnixStream) {
        let soon = Instant::now() + Duration::from_secs(1);
        let engine = self.registry.lock().unwrap().background(root, id, soon);
        if let Ok(engine) = engine {
            let moves = engine
                .handle
                .last()
                .ok()
                .map(|o| o.moves(engine.book.changed()));
            engine.book.hold(wait, line, moves);
        }
    }

    /// Tell a read of the cleaner what waits. Whether the daemon stops.
    pub(in crate::service) fn gives_way(&self) -> bool {
        let registry = self.registry.lock().unwrap();
        if self.calls.load(Relaxed) > 0 || !registry.rests() {
            registry.way.edit.store(true, Relaxed);
        }
        registry.stopping
    }

    /// Sole supervisor. Never join, poll a join handle or wait under the map lock.
    pub(in crate::service) fn tick(&self, now: Instant) {
        self.shared.tick();
        self.reap_history(now);
        let candidates = self.registry.lock().unwrap().candidates(now);
        for (root, h) in candidates {
            let done = h.handle.finished();
            if let Ok(o) = h.handle.last() {
                h.book.moved(o.moves(h.book.changed()), now);
            }
            {
                let mut r = self.registry.lock().unwrap();
                if r.changing {
                    continue;
                }
                let Some(slot) = r.roots.get_mut(&root) else {
                    continue;
                };
                if slot.owner().is_none_or(|current| !Arc::ptr_eq(current, &h)) {
                    continue;
                }
                match slot {
                    Slot::Active { activity, .. } => {
                        if !done && !activity.expired(now, h.handle.last().ok()) {
                            continue;
                        }
                        h.stop();
                        *slot = Slot::Draining(h.clone());
                    }
                    Slot::Draining(_) => (),
                    _ => continue,
                }
            }
            if done {
                let exit = h
                    .handle
                    .retire(Instant::now() + Duration::from_secs(1))
                    .and_then(|exit| h.book.fence().map(|_| exit));
                let mut r = self.registry.lock().unwrap();
                match exit {
                    Ok(exit) => {
                        r.record(exit);
                        r.roots.remove(&root);
                    }
                    Err(_) => {
                        r.roots.insert(root, Slot::Quarantined(h));
                        r.fail();
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/service/pressure.rs"]
mod pressure;
