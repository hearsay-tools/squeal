use super::*;
use queue::Wake;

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
    /// As cancelled: the remote machine did not run the other files, and
    /// this one runs them when their lane has room here.
    Returned,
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
    /// Like Unstable, with the cause of the timed rest at the selected key.
    Refused(RestCause),
    Unknown,
}

/// What becomes of a file that a run did not report.
#[derive(Clone, Copy, PartialEq)]
enum Silent {
    /// Queued again in smaller runs.
    Split,
    Queued,
    Unknown,
}

impl Flight {
    /// Like stable's requeueFile, give the silent tail of a launched backlog
    /// group a new place among ties. A refused result is not silence. A
    /// replacement, a wait or a requested run keeps the place it was given.
    fn rotates(&self, end: End, entry: &Entry) -> bool {
        self.cancelled == Some(Cancel::Backlog)
            && matches!(end, End::Cancelled | End::Completed)
            && self.tier.kind == Kind::Backlog
            && !self.tier.many
            && entry.origin == Origin::Backlog
            && entry.batch.is_none()
            && !entry.requested
            && !entry.work.forced
            && !entry.work.second
            && !entry.work.remote()
            && entry.work.group.is_none()
    }

    fn silent(&self, end: End) -> Silent {
        let tier = &self.tier;
        if end == End::TimedOut || self.cancelled == Some(Cancel::Timeout) {
            if tier.files.len() > 1 && tier.kind != Kind::Slow {
                Silent::Split
            } else {
                Silent::Unknown
            }
        } else if matches!(end, End::Cancelled | End::Returned)
            || (end == End::Completed && self.cancelled.is_some())
        {
            Silent::Queued
        } else {
            Silent::Unknown
        }
    }
}

impl Scheduler {
    /// Frozen key/revision and routing facts, even after re-key or deletion.
    pub fn selected(&self, run: RunId, id: FileId) -> Option<&Work> {
        let f = self.flights.get(&run).or_else(|| self.waiting.get(&run))?;
        f.selected.get(&id)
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

    /// The files of a run that have not ended yet.
    pub fn left_of(&self, run: RunId) -> usize {
        let left = |f: &Flight| f.tier.files.len() - f.ended.len();
        self.flights.get(&run).map_or(0, left)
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

    pub(super) fn record_cancel(&mut self, now: u64, run: RunId, reason: Cancel) {
        let f = self.flights.get_mut(&run).unwrap();
        if f.tier.kind == Kind::Backlog
            && !f.tier.many
            && matches!(reason, Cancel::Backlog | Cancel::Superseded)
        {
            self.quiet.cancelled(now, f.tier.lane);
        }
        f.hung = f.hung_at().is_some_and(|at| at <= now);
        f.cancelled = Some(reason);
        if reason == Cancel::Backlog {
            self.pardon(run);
        }
    }

    fn preempt(&self, f: &Flight, now: u64, wake: &mut Wake) -> Option<Cancel> {
        let tier = &f.tier;
        // The run of a named check, or of the slow tests, which nothing cuts.
        let group = f.group().filter(|_| tier.kind == Kind::Slow);
        let group = group.map(|id| &self.groups[&id]);
        if f.slot
            || f.selected[&tier.files[0]].slot.is_some()
            || group.is_some_and(|g| !g.policy.cuts)
            || f.ended.len() == tier.files.len()
        {
            return None;
        }
        let left = tier.files.iter().filter(|id| !f.ended.contains(id));
        // A key can move without an edit: by what the file's own run read, or
        // by what another run wrote. Nobody waits for that, so a run in the
        // background goes on for the other files (032-760).
        let background = matches!(tier.kind, Kind::Backlog | Kind::Turn);
        let replaced = |id: &FileId| {
            (self.files.get(id)).is_none_or(|e| {
                e.phase != Phase::Running(tier.id) && !e.by_run && (e.by_edit || !background)
            })
        };
        // A named batch runs on: its edited member runs beside it.
        if tier.kind != Kind::Batch && left.clone().all(replaced) {
            return Some(Cancel::Superseded);
        }
        // Only work that could follow makes a run give way: what this lane's
        // fast tiers may start, or an asked group.
        let own = |e: &Entry| e.by_run && f.selected.contains_key(&e.work.id);
        let due = || (self.due(now)).filter(|e| e.work.lane == tier.lane && !own(e));
        // The other ones of its own edit are due as well, and what a second
        // look goes before.
        let looks = f.selected[&tier.files[0]].second;
        let after = |e: &Entry| (f.tier.many && e.work.many) || (looks && e.work.older);
        let edits = || due().any(|e| e.origin == Origin::Edit && !after(e));
        let spared = tier.kind == Kind::Backlog && self.spares(f, now);
        if let Some(at) = f.hung_at().filter(|_| spared) {
            wake.at(at);
        }
        if tier.kind == Kind::Backlog
            && (!spared && (left.clone().any(replaced) || edits()) || self.makes_room(f, now))
        {
            return Some(Cancel::Backlog);
        }
        if tier.kind == Kind::Turn || group.is_some_and(|g| !g.at_edit()) {
            return None;
        }
        let mut rank = u64::MAX;
        for e in left.filter_map(|id| self.files.get(id)) {
            if e.cut || e.work.slot.is_some() {
                return None;
            }
            rank = rank.min(e.batch.unwrap_or(u64::MAX));
        }
        // A named check's files wait in a lane of their own.
        let later = |e: &Entry| e.origin == Origin::Edit && e.seq > f.seq;
        let mates = || {
            let mates = self.pending().filter(|e| e.work.group == f.group());
            mates.filter(|e| e.work.lane == tier.lane && e.ready_at <= now && !own(e))
        };
        let waiting = if group.is_some() {
            mates().any(later)
        } else {
            due().any(|e| {
                e.batch.is_some_and(|b| b < rank)
                    || (tier.kind != Kind::Batch && !spared && later(e))
            })
        };
        if waiting {
            let end = tier.estimated_end;
            if end - now as f64 > 30_000.0 || now as f64 >= end + 30_000.0 {
                return Some(Cancel::Yield);
            }
            wake.at((end + 30_000.0).ceil() as u64);
        }
        None
    }

    /// Whether `finish` will leave a file of this run without a result and not
    /// queue it again. A refused one is not said here: it can rest.
    pub fn leaves_unknown(&self, run: RunId, end: End, report: Option<Report>) -> bool {
        let Some(f) = self.flights.get(&run).filter(|_| end != End::NotStarted) else {
            return false;
        };
        match report {
            Some(report) => report == Report::Unknown,
            None => f.silent(end) == Silent::Unknown,
        }
    }

    /// How long the longest file of a run took, said before `finish`. Files that
    /// wait beside very many others and have no time of their own count as this.
    pub fn took(&mut self, run: RunId, ms: u64) {
        let many = |e: &Entry| e.work.many.then_some(e.work.lane);
        let waiting: BTreeSet<_> = self.pending().filter_map(many).collect();
        self.shown.retain(|lane, _| waiting.contains(lane));
        if let Some(f) = self.flights.get(&run)
            && waiting.contains(&f.tier.lane)
        {
            let longest = self.shown.entry(f.tier.lane).or_default();
            *longest = ms.max(*longest);
        }
    }

    /// Close a run once. Missing or contradictory evidence never marks a file settled.
    /// The caller checks key and input stability before passing `Accepted` (032-53).
    pub fn finish(
        &mut self,
        run: RunId,
        end: End,
        reports: impl IntoIterator<Item = (FileId, Report)>,
    ) -> bool {
        let f = self.flights.remove(&run);
        let Some(f) = f.or_else(|| self.waiting.remove(&run)) else {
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
        self.note_end(&f, results.values().any(|r| *r == Report::Accepted));
        let incomplete = f
            .tier
            .files
            .iter()
            .filter(|id| !results.contains_key(id))
            .count();
        let silent = f.silent(end);
        let whole = f.cancelled.is_none() && end != End::Cancelled;
        for &id in &f.tier.files {
            let asked = (self.files.get(&id)).is_some_and(|e| self.asked_only(&e.work));
            let names = (self.files.get(&id)).and_then(|e| self.names_moved(&f, &e.work));
            let Some(entry) = self.files.get_mut(&id) else {
                continue;
            };
            let runs = entry.phase == Phase::Running(run);
            let refused = matches!(
                results.get(&id),
                Some(Report::Unstable | Report::Refused(_))
            ) && end != End::NotStarted;
            if runs && refused {
                let cut = f.cancelled == Some(Cancel::Backlog);
                let cause = match results.get(&id) {
                    Some(&Report::Refused(cause)) => Some(cause),
                    _ => None,
                };
                entry.refuse(run, (asked, cut), names.as_ref(), cause);
            }
            // It had no turn, or needs another: no edit has cut that run. Its key
            // can have moved already, and an edit given it a better place.
            let again = refused && whole && entry.phase == Phase::Queued;
            if again || runs && end == End::NotStarted {
                let before = f.selected[&id].priority;
                entry.work.priority = entry.work.priority.min(before);
            }
            if !runs {
                let cause = match results.get(&id) {
                    Some(&Report::Refused(cause)) => Some(cause),
                    _ => None,
                };
                entry.refused_since(run, cause);
                continue;
            }
            if end != End::NotStarted {
                entry.claim = Default::default();
            }
            entry.phase = match results.get(&id) {
                _ if end == End::NotStarted => Phase::Queued,
                Some(Report::Accepted) => Phase::Settled,
                Some(Report::Unstable | Report::Refused(_)) => entry.phase,
                None if silent == Silent::Split => {
                    entry.cap = (incomplete / 2).max(1);
                    Phase::Queued
                }
                None if silent == Silent::Queued => Phase::Queued,
                _ => Phase::Unknown,
            };
            if entry.phase != Phase::Queued {
                entry.batch = None;
                entry.explicit = false;
            } else {
                entry.lost_starts = entry.lost_starts.saturating_add(1);
                // What hung would hang in the run of the edit that cut it too.
                entry.cut |= f.cancelled == Some(Cancel::Yield) || f.hung;
                entry.work.here |= end == End::Returned;
                if !results.contains_key(&id) && f.rotates(end, entry) {
                    self.files.get_mut(&id).unwrap().seq = self.sequence();
                }
            }
        }
        self.end_setups(&f);
        self.catch_up_setups(&f);
        true
    }
}
