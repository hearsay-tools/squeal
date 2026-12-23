use super::*;
use queue::{REFUSED, Wake};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cancel {
    Superseded,
    Backlog,
    Timeout,
    Yield,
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
    /// Frozen key/revision and routing facts, even after re-key or deletion.
    pub fn selected(&self, run: RunId, id: FileId) -> Option<&Work> {
        self.flights.get(&run)?.selected.get(&id)
    }

    /// Progress only. The final report, not this event, settles a file.
    pub fn file_ended(&mut self, now: u64, run: RunId, id: FileId) -> bool {
        let Some(f) = self.flights.get_mut(&run) else {
            return false;
        };
        let ended = f.selected.contains_key(&id) && f.ended.insert(id);
        if ended {
            f.progress = now;
        }
        ended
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
                if self.hold.is_some() {
                    None
                } else {
                    self.preempt(f, now, wake)
                }
            };
            if let Some(reason) = reason {
                self.record_cancel(now, run, reason);
                return Some(Step::Cancel(run, reason));
            }
        }
        None
    }

    /// For an owner that cannot `step` while this tier runs (032-354): the
    /// backlog rules of `preempt`, for this one running backlog tier only.
    /// Never starts a tier. A due deadline (the owner's timeout) and a hold
    /// win, as in `cancellations`; it decides once, then the run is cut.
    pub fn backlog_cancellation(&mut self, now: u64, run: RunId) -> Option<Cancel> {
        let f = self.flights.get(&run)?;
        if f.tier.kind != Kind::Backlog
            || f.cancelled.is_some()
            || f.tier.deadline.is_some_and(|d| d <= now)
            || self.hold.is_some_and(|end| end > now)
        {
            return None;
        }
        let reason = self
            .preempt(f, now, &mut Wake::default())
            .filter(|r| matches!(r, Cancel::Backlog | Cancel::Superseded))?;
        self.record_cancel(now, run, reason);
        Some(reason)
    }

    fn record_cancel(&mut self, now: u64, run: RunId, reason: Cancel) {
        let f = self.flights.get_mut(&run).unwrap();
        if f.tier.kind == Kind::Backlog && matches!(reason, Cancel::Backlog | Cancel::Superseded) {
            self.quiet.cancelled(now, f.tier.lane);
        }
        f.cancelled = Some(reason);
    }

    fn preempt(&self, f: &Flight, now: u64, wake: &mut Wake) -> Option<Cancel> {
        let tier = &f.tier;
        if f.slot
            || f.selected[&tier.files[0]].slot.is_some()
            || tier.kind == Kind::Slow
            || f.ended.len() == tier.files.len()
        {
            return None;
        }
        let left = tier.files.iter().filter(|id| !f.ended.contains(id));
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
                .any(|e| e.ready_at <= now && e.work.lane == tier.lane && e.origin == Origin::Edit)
        };
        if tier.kind == Kind::Backlog && (left.clone().any(replaced) || edits()) {
            return Some(Cancel::Backlog);
        }
        if tier.kind == Kind::Turn {
            return None;
        }
        let mut rank = u64::MAX;
        for e in left.filter_map(|id| self.files.get(id)) {
            if e.cut || e.work.slot.is_some() {
                return None;
            }
            rank = rank.min(e.batch.unwrap_or(u64::MAX));
        }
        let waiting = self.pending().any(|e| {
            e.ready_at <= now
                && e.work.lane == tier.lane
                && (e.batch.is_some_and(|b| b < rank)
                    || (tier.kind != Kind::Batch && e.origin == Origin::Edit && e.seq > f.seq))
        });
        if waiting {
            let end = tier.estimated_end;
            if end - now as f64 > 30_000.0 || now as f64 >= end + 30_000.0 {
                return Some(Cancel::Yield);
            }
            wake.at((end + 30_000.0).ceil() as u64);
        }
        None
    }

    /// Is this the last run of the file if it reports `Unstable`?
    pub fn last_try(&self, run: RunId, id: FileId) -> bool {
        self.files
            .get(&id)
            .is_some_and(|e| e.phase == Phase::Running(run) && e.spent(1))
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
        // An offer is not an acquisition. Undo the immediate launch if the
        // caller lost a race, never roll back a later admission in another lane.
        if let Some((last, turns)) = self.before_start
            && last == run
        {
            if end == End::NotStarted {
                self.turns = turns;
            }
            self.before_start = None;
        }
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
                    entry.refused += 1;
                    if entry.spent(0) {
                        Phase::Unknown
                    } else {
                        Phase::Queued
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
            if entry.phase != Phase::Queued {
                entry.batch = None;
            } else if f.cancelled == Some(Cancel::Yield) {
                entry.cut = true;
            }
        }
        true
    }
}

impl Entry {
    /// Would `more` refusals leave no run?
    fn spent(&self, more: u8) -> bool {
        self.discards + more >= 3 || self.refused + more >= REFUSED
    }
}
