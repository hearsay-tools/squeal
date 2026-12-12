use super::*;
use queue::Wake;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cancel {
    Superseded,
    Backlog,
    Timeout,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum End {
    Completed,
    Cancelled,
    TimedOut,
    Lost,
    /// Admission or submission failed before the host began running.
    NotStarted,
}

/// Supplied by result acceptance, not inferred from a runner's file-end notice.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Report {
    /// A validated outcome, including a failure. Never means "pass" by itself.
    Accepted,
    Unstable,
    Unknown,
}

impl Scheduler {
    /// Progress only. The final report, not this event, settles a file.
    pub fn file_ended(&mut self, run: RunId, id: FileId) -> bool {
        self.flights
            .get_mut(&run)
            .is_some_and(|f| f.tier.files.contains(&id) && f.ended.insert(id))
    }

    pub(super) fn cancellations(&mut self, now: u64, wake: &mut Wake) -> Option<Step> {
        for (&run, f) in &self.flights {
            if f.cancelled.is_some() {
                continue;
            }
            let reason = if let Some(deadline) = f.tier.deadline
                && deadline <= now
            {
                Some(Cancel::Timeout)
            } else {
                if let Some(deadline) = f.tier.deadline {
                    wake.at(deadline);
                }
                self.preempt(f)
            };
            if let Some(reason) = reason {
                if f.tier.kind == Kind::Backlog && reason != Cancel::Timeout {
                    self.quiet.cancelled(now, f.tier.lane);
                }
                self.flights.get_mut(&run).unwrap().cancelled = Some(reason);
                return Some(Step::Cancel(run, reason));
            }
        }
        None
    }

    fn preempt(&self, f: &Flight) -> Option<Cancel> {
        let tier = &f.tier;
        if f.slot || tier.kind == Kind::Slow || f.ended.len() == tier.files.len() {
            return None;
        }
        let mut left = tier.files.iter().filter(|id| !f.ended.contains(id));
        let replaced = |id: &FileId| {
            self.files
                .get(id)
                .is_none_or(|e| e.phase != Phase::Running(tier.id))
        };
        if left.clone().all(replaced) {
            return Some(Cancel::Superseded);
        }
        let edits = || {
            self.pending()
                .any(|e| e.work.lane == tier.lane && e.origin == Origin::Edit)
        };
        if tier.kind == Kind::Backlog && (left.any(replaced) || edits()) {
            return Some(Cancel::Backlog);
        }
        None
    }

    /// Close a run once. Missing or contradictory evidence never marks a file settled.
    /// The caller checks key and input stability before passing `Accepted` (032-53).
    pub fn finish(
        &mut self,
        run: RunId,
        end: End,
        reports: impl IntoIterator<Item = (FileId, Report)>,
    ) -> bool {
        let Some(f) = self.flights.remove(&run) else {
            return false;
        };
        let mut results = BTreeMap::new();
        for (id, report) in reports {
            results
                .entry(id)
                .and_modify(|r| *r = Report::Unknown)
                .or_insert(report);
        }
        let incomplete = f
            .tier
            .files
            .iter()
            .filter(|id| !results.contains_key(id))
            .count();
        let timeout = end == End::TimedOut || f.cancelled == Some(Cancel::Timeout);
        let split = timeout && f.tier.files.len() > 1 && f.tier.kind != Kind::Slow;
        for id in f.tier.files {
            let Some(entry) = self.files.get_mut(&id) else {
                continue;
            };
            if entry.phase != Phase::Running(run) {
                continue;
            }
            entry.phase = match results.get(&id) {
                _ if end == End::NotStarted => Phase::Queued,
                Some(Report::Accepted) => Phase::Settled,
                Some(Report::Unstable) => {
                    entry.discards += 1;
                    if entry.discards < 3 {
                        Phase::Queued
                    } else {
                        Phase::Unknown
                    }
                }
                None if split => {
                    entry.cap = (incomplete / 2).max(1);
                    Phase::Queued
                }
                None if !timeout
                    && (end == End::Cancelled
                        || (end == End::Completed && f.cancelled.is_some())) =>
                {
                    Phase::Queued
                }
                _ => Phase::Unknown,
            };
        }
        true
    }
}
