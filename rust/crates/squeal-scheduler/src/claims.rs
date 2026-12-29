//! 001-205: a wait belongs to the queued key, never to the other worktree.
use super::*;

#[derive(Default)]
pub(super) struct Claim {
    /// From first sight, on this scheduler's monotonic clock.
    until: Option<u64>,
    /// The store had a result. If lookup refused that run, run here.
    checked: Option<String>,
}

impl Entry {
    fn shares(&self, key: &str) -> bool {
        !self.work.forced
            && !self.work.second
            && self.work.key == key
            && !self.work.edited
            && self.origin != Origin::Edit
    }

    pub(super) fn wake_claim(&mut self) {
        if self.claim.until.is_some() {
            self.ready_at = 0;
        }
    }
}

impl Scheduler {
    /// A named file can still take a finished result, but never waits for a
    /// run elsewhere. The same goes for a file whose wait has expired.
    pub fn share(&self, id: FileId, key: &str, now: u64) -> Option<(bool, Option<&str>)> {
        let e = self.files.get(&id)?;
        let wait = !e.explicit && e.claim.until.is_none_or(|end| now < end);
        e.shares(key).then_some((wait, e.claim.checked.as_deref()))
    }

    /// Defer only this exact queued key. The owner looks up stored runs in
    /// batches; if a lookup fails the scheduler still has its ordinary wake.
    pub fn wait_on_peer(
        &mut self,
        now: u64,
        id: FileId,
        key: &str,
        stored: Option<String>,
    ) -> bool {
        let Some(e) = self.files.get_mut(&id) else {
            return false;
        };
        if e.phase != Phase::Queued || !e.shares(key) {
            return false;
        }
        let bound = self
            .policy
            .timeout_ms
            .map_or(600_000, |t| t.saturating_add(6000));
        let end = *e.claim.until.get_or_insert(now.saturating_add(bound));
        if let Some(run) = stored {
            e.claim.checked = Some(run);
        } else if e.explicit || now >= end {
            return false;
        }
        self.defer(id, key, end.min(now.saturating_add(1000)))
    }
}
