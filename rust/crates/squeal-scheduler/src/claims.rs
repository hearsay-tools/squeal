//! 001-205: a wait belongs to the queued key, never to the other worktree.
use super::*;

/// The writer found a run in progress or a result the next listing must judge.
pub enum Peer {
    Running(String),
    Stored(String),
}

#[derive(Default)]
pub(super) struct Claim {
    /// From first sight, on this scheduler's monotonic clock.
    until: Option<u64>,
    owner: Option<String>,
    /// Knowing a row exists is not proof that lookup has tried it.
    pending: Option<String>,
    /// If lookup refused that run, run here instead of looking it up again.
    checked: Option<String>,
}

impl Entry {
    /// The first tests of an edit do not wait (011 C4 step 4). Whatever else a
    /// change reaches does: that a file reads an edited one is no reason to run
    /// it in each worktree (032-1230).
    fn shares(&self, key: &str) -> bool {
        self.phase.goes_on(&[])
            && !self.work.forced
            && !self.work.second
            && self.work.key == key
            && self.origin != Origin::Edit
    }

    pub(super) fn wake_claim(&mut self) {
        if self.claim.until.is_some() {
            self.ready_at = 0;
            self.claim.owner = None;
        }
    }
}

impl Scheduler {
    /// Only a background miss can be paid by retaining an existing witness.
    /// A named wait can join its answer, but a requested run is separate work.
    pub fn background_queue(&self, id: FileId, key: &str, revision: u64) -> bool {
        self.files.get(&id).is_some_and(|e| {
            e.phase == Phase::Queued
                && e.work.key == key
                && e.work.revision <= revision
                && !e.work.forced
                && !e.work.second
                && !e.work.edited
                && e.work.group.is_none()
                && !e.requested
                && !e.commit_asked
        })
    }

    /// A named file can still take a finished result, but never waits for a
    /// run elsewhere. The same goes for a file whose wait has expired.
    pub fn share(&self, id: FileId, key: &str, now: u64) -> Option<(bool, Option<&str>)> {
        let e = self.files.get(&id)?;
        let wait = !e.explicit && e.claim.until.is_none_or(|end| now < end);
        e.shares(key).then_some((wait, e.claim.checked.as_deref()))
    }

    /// `None`: a batch of results from the local writer, not yet read.
    /// The deadline also recovers a missed post or a dead stable daemon.
    pub fn wait_on_peer(&mut self, now: u64, id: FileId, key: &str, peer: Option<Peer>) -> bool {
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
        match peer {
            Some(Peer::Stored(run)) => {
                e.claim.pending = Some(run);
                e.claim.owner = None;
            }
            _ if e.explicit || now >= end => return false,
            Some(Peer::Running(owner)) => {
                self.peer_waits.insert(id);
                e.claim.owner = Some(owner);
            }
            None => e.claim.owner = None,
        }
        // The native result is already available. Batch it into the next
        // listing rather than racing the one-second liveness recheck.
        let delay = if e.claim.owner.is_none() {
            15_000
        } else {
            1000
        };
        self.defer(id, key, end.min(now.saturating_add(delay)))
    }

    /// The listing already judged this peer failure before queuing the file.
    /// A different run at the same key still needs its own lookup.
    pub fn rejected(&mut self, id: FileId, key: &str, run: String) {
        if let Some(e) = self.files.get_mut(&id)
            && e.phase == Phase::Queued
            && e.shares(key)
        {
            e.claim.checked = Some(run);
        }
    }

    /// Only after the ordinary lookup ran, not when it was requested.
    pub fn looked_up(&mut self, id: FileId, key: &str) {
        if let Some(e) = self.files.get_mut(&id)
            && e.phase == Phase::Queued
            && e.work.key == key
            && e.claim.owner.is_none()
            && e.claim.until.is_some()
        {
            e.ready_at = 0;
            if let Some(run) = e.claim.pending.take() {
                e.claim.checked = Some(run);
            }
        }
    }

    /// A cancellation or a lost host frees the place without storing a result.
    pub fn release_peer(&mut self, id: FileId, key: &str, owner: &str) -> bool {
        if let Some(e) = self.files.get_mut(&id)
            && e.phase == Phase::Queued
            && e.work.key == key
            && e.claim.owner.as_deref() == Some(owner)
        {
            e.wake_claim();
            true
        } else {
            false
        }
    }
}

impl Scheduler {
    /// A named wait, a replacement key or an expired delay no longer counts.
    pub fn waiting_for(&self, id: FileId, now: u64) -> Option<&str> {
        let e = self.files.get(&id)?;
        (e.phase == Phase::Queued && e.ready_at > now).then_some(e.claim.owner.as_deref())?
    }

    /// For ps, sampled once a second. Only visit files that have waited.
    pub fn peer_wait(&mut self, now: u64) -> Option<(usize, String)> {
        if self.peer_waits.is_empty() {
            return None;
        }
        let mut ids = std::mem::take(&mut self.peer_waits);
        ids.retain(|&id| self.waiting_for(id, now).is_some());
        self.peer_waits = ids;
        let owner = self.waiting_for(*self.peer_waits.first()?, now)?;
        Some((self.peer_waits.len(), owner.to_owned()))
    }
}
