//! One supervisor polls completion and inactivity. A caller that times out
//! transfers the retiring handle to this path, never to a replacement.
use super::*;
use crate::registration::Observation;

// A client that vanished before startup or with a persistently unhealthy
// engine cannot keep a clone forever. Never interrupt a run or write here.
const STUCK: Duration = Duration::from_secs(1800);

pub(super) struct Activity {
    since: Instant,
    progress: Option<(i64, u64, u64)>,
}
impl Activity {
    pub(super) fn new() -> Self {
        Self {
            since: Instant::now(),
            progress: None,
        }
    }
    pub(super) fn touch(&mut self, now: Instant) {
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
        now.duration_since(self.since) >= if healthy { UNUSED } else { STUCK }
    }
}

impl Registry {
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
    /// Sole supervisor. Never join, poll a join handle or wait under the map lock.
    pub(in crate::service) fn tick(&self, now: Instant) {
        self.shared.tick();
        self.reap_history(now);
        let candidates = self.registry.lock().unwrap().candidates(now);
        for (root, h) in candidates {
            let done = h.handle.finished();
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
