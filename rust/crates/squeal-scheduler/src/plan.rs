use super::*;
use queue::Wake;
use std::{cell::Cell, cmp::Reverse};
use width::{allocate, estimate_ms, one_of_many, pool_of, ungranted};

impl Entry {
    pub(super) fn first(&self) -> bool {
        self.origin == Origin::Edit || (self.batch.is_some() && !self.broad)
    }

    /// An edit since the start, or a named wait for one.
    pub(super) fn edits(&self) -> bool {
        self.first() && !self.older()
    }

    /// Changed before the daemon started, and no named wait moved it up.
    fn older(&self) -> bool {
        self.work.older && self.batch.is_none()
    }

    /// Only looks again at a new failure, and no named wait moved it up.
    fn looks(&self) -> bool {
        self.work.second && self.batch.is_none()
    }

    /// Runs only in a fair turn while files like `lead` keep coming.
    fn behind(&self, lead: &Entry) -> bool {
        !self.first() || (self.older() && !lead.older())
    }

    pub(super) fn order(&self) -> (Origin, u64, u8, bool, bool, Priority, u64, u64) {
        let catch_up = self.origin == Origin::CatchUp && !self.first();
        let edited = self.work.priority == Priority::Edited;
        let unknown = if edited && !catch_up { 0 } else { u64::MAX };
        let priority = if catch_up && edited {
            Priority::Direct
        } else {
            self.work.priority
        };
        (
            if self.first() || self.looks() {
                Origin::Edit
            } else if self.is_broad() {
                Origin::EditCatchUp
            } else {
                self.origin
            },
            self.batch.unwrap_or(u64::MAX),
            // A second look is behind newer edits and before the older ones.
            match self.looks() {
                true => 1,
                false => 2 * u8::from(self.older()),
            },
            self.work.many,
            self.cut,
            priority,
            self.work.duration_ms.unwrap_or(unknown),
            self.seq,
        )
    }
}

pub(super) fn pick<'a>(queue: &[&'a Entry], kind: Kind, mut size: usize) -> Vec<&'a Entry> {
    let head = queue[0];
    let first = &head.work;
    let slot = first.slot.filter(|_| kind != Kind::Edit);
    if let Some(cap) = slot {
        size = size.min(cap.max(1));
    }
    let mut files = Vec::new();
    let mut min = u64::MAX;
    let mut max = 0;
    for &entry in queue {
        if files.len() == size {
            break;
        }
        if entry.work.lane != first.lane || files.len() >= entry.cap {
            continue;
        }
        if kind == Kind::Batch && entry.batch != head.batch {
            break;
        }
        // One host runs a tier. Another part of the lane is the next tier.
        if slot.is_none() && entry.work.part != first.part {
            continue;
        }
        let time = entry.work.duration_ms.unwrap_or(0);
        if slot.is_some() {
            let apart = first.part != entry.work.part || first.remote() != entry.work.remote();
            if !files.is_empty() && (time > 1_000 || max > 1_000 || apart) {
                break;
            }
        } else if matches!(kind, Kind::Edit | Kind::Turn) {
            if first.slot.is_some() && !entry.first() {
                continue;
            }
            if head.cut != entry.cut
                || head.left != entry.left
                || max.max(time) > min.min(time).saturating_mul(4).max(1_000)
            {
                continue;
            }
        }
        min = min.min(time);
        max = max.max(time);
        size = size.min(entry.cap);
        files.push(entry);
    }
    files
}

pub(super) struct Candidate {
    lane: Lane,
    files: Vec<FileId>,
    kind: Kind,
    allocation: Allocation,
    slot: bool,
    took_turn: bool,
    estimate: f64,
    pub(super) pool: PoolAsk,
}

impl Candidate {
    pub fn new(files: &[&Entry], kind: Kind, allocation: Allocation) -> Self {
        let workers = match allocation {
            Allocation::Local(n) | Allocation::Remote(Some(n)) => n,
            Allocation::Remote(None) if kind == Kind::Batch => 1,
            _ => files.len(),
        };
        Self {
            lane: files[0].work.lane,
            slot: files[0].work.slot.is_some() && matches!(kind, Kind::Turn | Kind::Backlog),
            kind,
            allocation,
            estimate: estimate_ms(files, workers),
            took_turn: files.iter().any(|e| e.behind(files[0])),
            pool: pool_of(kind, files),
            files: files.iter().map(|e| e.work.id).collect(),
        }
    }
}

/// What stands in one lane's way (TS `busyLanes`).
#[derive(Default)]
struct Held {
    /// Backlog slots with a run, on any machine.
    slots: usize,
    /// Those whose run has ended, up to the save.
    unsaved: usize,
    /// Another fast tier is in flight.
    tier: bool,
    /// First-group work of a slot runner is due.
    edits: bool,
    /// Some of it is not `Work::many`.
    now: bool,
    /// One of the slots has files of such an edit.
    many: bool,
}

/// The fast tiers in flight. A group's tier has a lane of its own.
struct Busy<'a> {
    scheduler: &'a Scheduler,
    lanes: BTreeMap<Lane, Held>,
}

impl<'a> Busy<'a> {
    fn new(scheduler: &'a Scheduler, now: u64) -> Self {
        let mut lanes = BTreeMap::<_, Held>::new();
        for f in scheduler.flights.values().filter(|f| f.group().is_none()) {
            let held = lanes.entry(f.tier.lane).or_default();
            if f.slot {
                held.slots += usize::from(!f.answered);
                held.unsaved += usize::from(f.answered);
                held.many |= f.tier.many;
            } else {
                held.tier = true;
            }
        }
        for e in scheduler.due(now) {
            if e.work.slot.is_some()
                && e.first()
                && let Some(held) = lanes.get_mut(&e.work.lane)
            {
                held.edits = true;
                held.now |= !e.work.many;
            }
        }
        Self { scheduler, lanes }
    }

    fn holds(&self, e: &Entry) -> bool {
        let Some(held) = self.lanes.get(&e.work.lane) else {
            return false;
        };
        if e.work.slot.is_none() {
            return true;
        }
        if e.first() && !e.work.many {
            // An old run of this file still owns it.
            held.tier || self.scheduler.runs(e.work.id)
        } else {
            // Here the pool bounds them too: one grant for each slot.
            let before = if e.first() { held.now } else { held.edits };
            before
                || held.slots >= self.scheduler.policy.tier_size
                // Where saving is slower than running, the runs wait for it.
                || held.unsaved >= self.scheduler.unsaved_limit()
                || self.scheduler.runs(e.work.id)
        }
    }

    /// Whether files of an edit run in this lane: then no more of them start
    /// without a permit.
    fn runs_edits(&self, lane: Lane) -> bool {
        (self.lanes.get(&lane)).is_some_and(|held| held.tier || held.many)
    }
}

impl Scheduler {
    pub fn runs(&self, id: FileId) -> bool {
        self.flights.values().any(|f| f.selected.contains_key(&id))
    }

    /// One of the backlog slots of a runner that has several.
    pub fn in_slot(&self, id: RunId) -> bool {
        self.flights.get(&id).is_some_and(|f| f.slot)
    }

    /// The run of a slot has ended: another file can have its place. The
    /// file itself stays taken until `finish`. Says whether it was a slot.
    pub fn answered(&mut self, id: RunId) -> bool {
        let slot = self.flights.get_mut(&id).filter(|f| f.slot);
        slot.map(|f| f.answered = true).is_some()
    }

    /// So many runs of slots may have ended and wait for their save: one look
    /// at the files can judge several of them (032-1034).
    pub fn unsaved_limit(&self) -> usize {
        16 * self.slots()
    }

    /// How many slots there are.
    pub fn slots(&self) -> usize {
        self.policy.tier_size
    }

    /// More files wait for a slot, so runs go on to end for a while, and no
    /// edit is due, nor a named file that has no slot to wait for.
    pub fn slots_go_on(&self, now: u64) -> bool {
        let mut more = false;
        !self.dormant
            && self.hold.is_none_or(|end| end <= now)
            && self.due(now).all(|e| {
                more |= e.work.slot.is_some();
                !e.first() || (e.origin != Origin::Edit && e.work.slot.is_some())
            })
            && more
    }

    /// A file waits that an edit changed or reached closely, or a named one.
    pub fn edit_is_due(&self, now: u64) -> bool {
        self.due(now).any(|e| e.first() && !e.work.many)
    }

    /// Whether this run has a file that an edit changed or reached.
    pub fn is_edit(&self, id: RunId) -> bool {
        self.files_of(id).any(|e| e.origin == Origin::Edit)
    }

    /// Whether an edit gave this run a place of its own, not one beside very
    /// many others (`Work::many`).
    pub fn is_own_edit(&self, id: RunId) -> bool {
        self.files_of(id)
            .any(|e| e.origin == Origin::Edit && !e.work.many)
    }

    /// The named waits that this run is for: each asked for all its files at once.
    pub fn batches_of(&self, id: RunId) -> impl Iterator<Item = u64> {
        self.files_of(id).filter_map(|e| e.batch)
    }

    fn files_of(&self, id: RunId) -> impl Iterator<Item = &Entry> {
        let files = self.flights.get(&id).into_iter();
        let files = files.flat_map(|f| &f.tier.files);
        files.filter_map(|id| self.files.get(id))
    }

    /// The named waits with a file that is queued or runs. `ended` do not run
    /// any more: only their results are missing.
    pub fn batches_that_go_on(&self, ended: &[RunId]) -> Vec<u64> {
        let mut on: Vec<_> = (self.files.values())
            .filter(|e| e.phase.goes_on(ended))
            .filter_map(|e| e.batch)
            .collect();
        on.sort_unstable();
        on.dedup();
        on
    }

    /// One admission per call. The offer callback must not acquire resources:
    /// the fit may shrink an offer or prefer an unleased edit instead.
    pub fn step(&mut self, now: u64, grant: impl FnMut(Ask) -> Option<Grant>) -> Step {
        self.step_with_slots(now, grant, |_, _, files| files.len())
    }

    /// Like `step`, but after a group's width is settled, try its shared slot
    /// once. The caller owns the returned prefix's permits until the run ends.
    /// A refusal starts nothing and spends no provisional CPU grant.
    pub fn step_with_slots(
        &mut self,
        now: u64,
        mut grant: impl FnMut(Ask) -> Option<Grant>,
        mut slots: impl FnMut(u32, usize, &[FileId]) -> usize,
    ) -> Step {
        let mut wake = Wake::default();
        self.quiet.expire(now);
        self.end_rests(now, &mut wake);
        self.waits.retain(|_, (_, end)| *end > now);
        for group in self.groups.values_mut() {
            group.charge(now);
        }
        self.hold = self.hold.filter(|&end| end > now);
        if let Some(cancel) = self.cancellations(now, &mut wake) {
            return cancel;
        }
        if self.dormant {
            return Step::Idle(wake.0);
        }
        if let Some(end) = self.hold {
            wake.at(end);
            return Step::Idle(wake.0);
        }
        for entry in self.pending().filter(|e| e.ready_at > now) {
            wake.at(entry.ready_at);
        }
        // The pool's first answer is on its way: nothing behind may pass, and
        // a slow file that needs no grant would run first. Behind a refused
        // lane the next one's ask can stay open as long as the pool is busy.
        let (mut waiting, mut refused) = (false, false);
        let mut asks = |ask| {
            let offer = grant(ask);
            waiting |= !refused && offer.is_some_and(|g| g.wait);
            refused |= offer.is_none();
            offer
        };
        let mut next = self.fast(now, &mut asks, &mut wake, None);
        if next.is_none() && !waiting {
            next = self.slow(now, &mut grant, &mut wake, &mut slots);
        }
        match next {
            Some(candidate) => Step::Start(self.begin(now, candidate, false)),
            None => Step::Idle(wake.0),
        }
    }

    /// Reopen only the warm batch slot, never an ordinary busy lane. A due
    /// backlog turn still goes first, so defer if it would win this offer.
    pub fn start_batch_while_beside(
        &mut self,
        now: u64,
        edit: RunId,
        mut grant: impl FnMut(Ask) -> Option<Grant>,
    ) -> Step {
        let Some(f) = self.flights.get(&edit) else {
            return Step::Idle(None);
        };
        if !f.beside
            || f.cancelled.is_some()
            || self.dormant
            || f.tier.deadline.is_some_and(|end| end <= now)
            || self
                .flights
                .iter()
                .any(|(id, o)| *id != edit && o.tier.lane == f.tier.lane && o.group().is_none())
        {
            return Step::Idle(None);
        }
        if let Some(end) = self.hold.filter(|&end| end > now) {
            return Step::Idle(Some(end));
        }
        let mut wake = Wake::default();
        for entry in self
            .pending()
            .filter(|e| e.ready_at > now && e.work.lane == f.tier.lane)
        {
            wake.at(entry.ready_at);
        }
        match self.fast(now, &mut grant, &mut wake, Some(&f.tier)) {
            Some(candidate) if candidate.kind == Kind::Batch => {
                Step::Start(self.begin(now, candidate, false))
            }
            _ => Step::Idle(wake.0),
        }
    }

    pub(super) fn fast(
        &self,
        now: u64,
        grant: &mut impl FnMut(Ask) -> Option<Grant>,
        wake: &mut Wake,
        beside: Option<&Tier>,
    ) -> Option<Candidate> {
        let busy = Busy::new(self, now);
        let asked = self.asked(now);
        let mut queue: Vec<_> = self
            .due(now)
            .filter(|e| !asked.holds(e))
            .filter(|e| match beside {
                None => !busy.holds(e),
                Some(tier) => e.work.lane == tier.lane && !tier.files.contains(&e.work.id),
            })
            .collect();
        if queue.is_empty() {
            return None;
        }
        queue.sort_unstable_by_key(|e| e.order());
        let mut batches: Vec<_> = queue
            .iter()
            .copied()
            .filter(|e| e.batch.is_some() && e.work.slot.is_none())
            .collect();
        // The pool hears one refused ask of a turn. Where that was a second
        // look's, no answer comes for the next one: refused as well.
        let (refused, after_looks) = (Cell::new(false), Cell::new(false));
        let unanswered = Cell::new(false);
        let mut grant = |ask| {
            let offer = grant(ask).filter(|g| !(g.wait && after_looks.get()));
            refused.set(refused.get() || offer.is_none());
            unanswered.set(offer.is_some_and(|g| g.wait));
            offer
        };
        let mut try_kind = |kind, files: Vec<&Entry>| {
            let mut eligible: Vec<_> = files
                .into_iter()
                .filter(|e| !self.quiet.holds(now, e, kind, wake))
                .collect();
            let size = match kind {
                Kind::Batch | Kind::Backlog => self.policy.backlog_size,
                _ => self.policy.tier_size,
            };
            while let Some(&head) = eligible.first() {
                let next = if kind == Kind::Edit && head.work.many {
                    one_of_many(
                        &eligible,
                        self.policy,
                        self.turns.many,
                        &self.shown,
                        busy.runs_edits(head.work.lane),
                        &mut grant,
                    )
                } else {
                    let like_it = |e: &&&Entry| {
                        let (one, other) = (&e.work, &head.work);
                        e.first() && (one.lane, one.part) == (other.lane, other.part)
                    };
                    let size = match kind {
                        Kind::Edit => {
                            ungranted(head, eligible.iter().filter(like_it).count(), size)
                        }
                        _ => size,
                    };
                    let mut selected = pick(&eligible, kind, size);
                    allocate(&mut selected, kind, self.policy, &mut grant)
                        .map(|allocation| Candidate::new(&selected, kind, allocation))
                };
                if next.is_some() {
                    return next;
                }
                wake.at(now.saturating_add(2_000));
                // Beside an edit's file its run takes others along. Alone they
                // are the background's, and wait for a turn of theirs.
                let goes_on = |e: &Entry| kind != Kind::Edit || e.first();
                eligible.retain(|e| e.work.lane != head.work.lane && goes_on(e));
            }
            None
        };
        let owed = self.turns.batch_turn || (self.turns.recent_tiers >= 4 && batches.is_empty());
        // Second looks run alone: an edit cuts them at once, and nothing else
        // waits where they are refused (032-985).
        let edit = queue[0].first() && !queue[0].older();
        if !edit || owed {
            let looks: Vec<_> = queue.iter().copied().filter(|e| e.looks()).collect();
            let kind = if edit { Kind::Turn } else { Kind::Backlog };
            if let Some(next) = try_kind(kind, looks) {
                return Some(next);
            }
            // An answer takes milliseconds, and a run of older files seconds.
            if !edit && unanswered.get() {
                return None;
            }
            after_looks.set(refused.get());
        }
        if !edit {
            queue.retain(|e| !e.looks());
        }
        let lead = *queue.first()?;
        let first = lead.first();
        // While edits keep coming, the catch-up of new ones and the older one
        // take turns. Without an edit the new one just goes first.
        if first && self.turns.older {
            queue.sort_by_key(|e| (!e.first(), !e.first() && !e.work.older));
        }
        if self.turns.batch_turn || (owed && first) {
            let files: Vec<_> = queue
                .iter()
                .copied()
                .filter(|e| e.behind(lead) && !e.looks())
                .collect();
            // An older edit is still an edit's work, so no permit can hold it.
            let edit = files.first().is_some_and(|e| e.first());
            let turn = try_kind(if edit { Kind::Edit } else { Kind::Turn }, files);
            // A refusal only falls through for first-group work, not a
            // second ask of the same pool for the same backlog files.
            if turn.is_some() || !first {
                return turn.map(|t| Candidate {
                    took_turn: true,
                    ..t
                });
            }
        }
        if !batches.is_empty() {
            batches.sort_unstable_by_key(|e| (e.batch, Reverse(e.work.duration_ms), e.seq));
            return try_kind(Kind::Batch, batches);
        }
        if first {
            try_kind(Kind::Edit, queue)
        } else {
            try_kind(Kind::Backlog, queue)
        }
    }

    pub(super) fn begin(&mut self, now: u64, next: Candidate, beside: bool) -> Tier {
        let id = RunId(self.sequence());
        let first = next.files[0];
        let tier = Tier {
            id,
            lane: next.lane,
            kind: next.kind,
            files: next.files,
            allocation: next.allocation,
            started_at: now,
            estimated_end: now as f64 + next.estimate,
            deadline: self.policy.timeout_ms.map(|ms| now.saturating_add(ms)),
            pool: next.pool,
            many: next.kind == Kind::Backlog && self.files[&first].work.many,
        };
        let mut selected = BTreeMap::new();
        for file in &tier.files {
            let entry = self.files.get_mut(file).unwrap();
            selected.insert(*file, entry.work.clone());
            entry.phase = Phase::Running(id);
            (entry.by_run, entry.itself) = (false, false);
            if matches!(next.kind, Kind::Backlog | Kind::Turn) {
                entry.takes_its_turn();
            }
        }
        if !(beside && next.kind == Kind::Edit) && next.kind != Kind::Slow {
            self.before_start = Some((id, self.turns));
            let lead = &self.files[&tier.files[0]];
            if tier.many || next.kind == Kind::Edit {
                self.turns.many = if tier.many { tier.files.len() } else { 0 };
            }
            let waiting = self
                .pending()
                .any(|e| e.work.group.is_none() && e.behind(lead));
            if !waiting || next.took_turn {
                self.turns.batch_turn = false;
                self.turns.recent_tiers = 0;
                if next.took_turn {
                    self.turns.older = !tier.files.iter().any(|f| self.files[f].work.older);
                }
            } else if next.kind == Kind::Batch {
                self.turns.batch_turn = true;
            } else {
                self.turns.recent_tiers += 1;
            }
        }
        self.flights.insert(
            id,
            Flight {
                beside,
                progress: now,
                tier: tier.clone(),
                selected,
                slot: next.slot,
                answered: false,
                seq: self.seq,
                cancelled: None,
                hung: false,
                ended: BTreeSet::new(),
                names: self.names.clone(),
            },
        );
        tier
    }
}
