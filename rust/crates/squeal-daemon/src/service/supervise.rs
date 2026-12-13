//! One supervisor polls completion and inactivity. A caller that times out
//! transfers the retiring handle to this path, never to a replacement.
use super::*;
impl Registry {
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
    /// Sole supervisor. Never join, poll a join handle or wait under the map lock.
    pub(in crate::service) fn tick(&self, now: Instant) {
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
