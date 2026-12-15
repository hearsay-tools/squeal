//! Explicit group requests use group lanes, never file promotion.
use super::*;
use squeal_scheduler::Origin;

impl WorktreeEngine {
    /// Request every keyed miss of each named test group in this inventory.
    /// Return the number of files queued or joined. A rekey can supersede them.
    pub fn request_groups(&mut self, names: &[String]) -> io::Result<usize> {
        self.wake_remote(false).map_err(io::Error::other)?;
        if !self.control().ready {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let mut wanted: HashSet<_> = names.iter().map(String::as_str).collect();
        let mut owners = HashSet::new();
        for (id, group) in self.config.facts.groups().iter().enumerate() {
            if group.select_kind() != "lint"
                && group.name.as_str().is_some_and(|name| wanted.remove(name))
            {
                owners.insert(id);
            }
        }
        // Reject the whole request before changing any entry, including on reload.
        if owners.is_empty() || !wanted.is_empty() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut queued = 0;
        let inventory = &self.inventory;
        for (id, _, key) in inventory.rows() {
            if !owners.contains(&inventory.owner(id))
                || (!key.unmade.is_empty() && self.remote().is_none())
                || key.key.is_empty()
            {
                continue;
            }
            match self.scheduler.state(id).map(|(_, phase)| phase) {
                Some(Phase::Settled) => continue,
                Some(Phase::Running(_)) => {
                    queued += 1;
                    continue;
                }
                Some(Phase::Queued) => (),
                Some(Phase::Unknown) | None => {
                    let file = inventory.file(&self.ledger, id);
                    let work = self.work(inventory, id, &file);
                    self.scheduler.enqueue(self.now, work, Origin::Backlog);
                }
            }
            queued += usize::from(self.scheduler.request(id, &key.key));
        }
        self.nudge_pending();
        if self.state == State::Quiet {
            self.reconcile();
        }
        Ok(queued)
    }

    /// Invalidate a cached sleep only. The next step checks all lanes against
    /// idle, hold, moment, ordering and load. A quiet engine wakes if runnable.
    pub fn nudge_pending(&mut self) {
        self.planner_wake = None;
    }
}
