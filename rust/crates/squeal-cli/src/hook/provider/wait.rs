//! Only the native Claude caller holds exclusion across registration grace,
//! the invocation driver's polls, the stream write and the eventual vote.
use super::{Client, Connection, Entry, Existing, Key, MISS, Root, active, generation};
use squeal_daemon::waiter_lock;
use std::{
    thread,
    time::{Duration, Instant},
};

impl Client<'_> {
    pub(super) fn wait(
        &mut self,
        root: &Root,
        key: Key,
        entry: &Entry,
        timeout_ms: u32,
        by: Instant,
    ) -> Connection {
        let s = &root.scratch;
        let timeout = by.min(self.origin + Duration::from_millis(timeout_ms.into()));
        let end = timeout.min(self.origin + Duration::from_secs(10));
        active(entry, end)?;
        let Some(lock) = waiter_lock::acquire(s, &key).map_err(|_| MISS)? else {
            return Ok(None);
        };
        self.waiter = Some(lock);
        let mut pinned = None;
        let mut existing = Existing::default();
        while Instant::now() < end {
            active(entry, end)?;
            if pinned.is_none() {
                pinned = generation(root, &key)?;
            }
            if pinned.is_some()
                && let Some(mut b) = existing.lookup(root, end)?
            {
                active(entry, end)?;
                b.generation = pinned;
                return Ok(Some(b));
            }
            thread::sleep(
                Duration::from_millis(100).min(end.saturating_duration_since(Instant::now())),
            );
        }
        // Unregistered grace is not timeout. Recheck absence before removal;
        // never infer departure once we have observed a registration.
        if pinned.is_none() && end < timeout {
            active(entry, timeout)?;
            if generation(root, &key)?.is_none() {
                active(entry, timeout)?;
                self.waiter
                    .take()
                    .ok_or(MISS)?
                    .release(true)
                    .map_err(|_| MISS)?;
            }
        }
        Ok(None)
    }
}
