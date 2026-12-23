use super::*;
use queue::Wake;
use std::cmp::Reverse;
use width::{allocate, estimate_ms, pool_of};

impl Entry {
    pub(super) fn first(&self) -> bool {
        self.origin == Origin::Edit || self.batch.is_some()
    }

    pub(super) fn order(&self) -> (Origin, u64, bool, Priority, u64, u64) {
        let catch_up = self.origin == Origin::CatchUp && !self.first();
        let edited = self.work.priority == Priority::Edited;
        let unknown = if edited && !catch_up { 0 } else { u64::MAX };
        let priority = if catch_up && edited {
            Priority::Direct
        } else {
            self.work.priority
        };
        (
            if self.first() {
                Origin::Edit
            } else {
                self.origin
            },
            self.batch.unwrap_or(u64::MAX),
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
        let time = entry.work.duration_ms.unwrap_or(0);
        if slot.is_some() {
            if !files.is_empty() && (time > 1_000 || max > 1_000 || first.part != entry.work.part) {
                break;
            }
        } else if matches!(kind, Kind::Edit | Kind::Turn) {
            if first.slot.is_some() && !entry.first() {
                continue;
            }
            if head.cut != entry.cut || max.max(time) > min.min(time).saturating_mul(4).max(1_000) {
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
    took_backlog: bool,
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
            took_backlog: files.iter().any(|e| !e.first()),
            pool: pool_of(kind, files),
            files: files.iter().map(|e| e.work.id).collect(),
        }
    }
}

impl Scheduler {
    fn busy(&self, entry: &Entry) -> bool {
        let mut slots = 0;
        for f in self
            .flights
            .values()
            .filter(|f| f.tier.lane == entry.work.lane)
        {
            if entry.work.slot.is_none() || f.tier.files.contains(&entry.work.id) {
                return true;
            }
            if f.slot {
                slots += 1;
            } else if entry.first() {
                return true;
            }
        }
        slots >= self.policy.tier_size && !entry.first()
    }

    /// One admission per call. The offer callback must not acquire resources:
    /// the fit may shrink an offer or prefer an unleased edit instead.
    pub fn step(&mut self, now: u64, mut grant: impl FnMut(Ask) -> Option<Grant>) -> Step {
        let mut wake = Wake::default();
        self.quiet.expire(now);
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
        let next = self
            .fast(now, &mut grant, &mut wake, None)
            .or_else(|| self.slow(now, &mut grant, &mut wake));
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
                .running()
                .any(|t| t.id != edit && t.lane == f.tier.lane)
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

    fn fast(
        &self,
        now: u64,
        grant: &mut impl FnMut(Ask) -> Option<Grant>,
        wake: &mut Wake,
        beside: Option<&Tier>,
    ) -> Option<Candidate> {
        let mut queue: Vec<_> = self
            .pending()
            .filter(|e| e.work.group.is_none() && e.ready_at <= now)
            .filter(|e| match beside {
                None => !self.busy(e),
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
        let first = queue[0].first();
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
                let mut selected = pick(&eligible, kind, size);
                if let Some(allocation) = allocate(&mut selected, kind, self.policy, grant) {
                    return Some(Candidate::new(&selected, kind, allocation));
                }
                wake.at(now.saturating_add(2_000));
                eligible.retain(|e| e.work.lane != head.work.lane);
            }
            None
        };
        if self.turns.batch_turn || (self.turns.recent_tiers >= 4 && first && batches.is_empty()) {
            let turn = try_kind(
                Kind::Turn,
                queue.iter().copied().filter(|e| !e.first()).collect(),
            );
            // A refusal only falls through for first-group work, not a
            // second ask of the same pool for the same backlog files.
            if turn.is_some() || !first {
                return turn;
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
        };
        let mut selected = BTreeMap::new();
        for file in &tier.files {
            selected.insert(*file, self.files[file].work.clone());
            self.files.get_mut(file).unwrap().phase = Phase::Running(id);
        }
        if !beside && next.kind != Kind::Slow {
            self.before_start = Some((id, self.turns));
            let waiting = self.pending().any(|e| e.work.group.is_none() && !e.first());
            if !waiting || next.took_backlog {
                self.turns.batch_turn = false;
                self.turns.recent_tiers = 0;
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
                tier: tier.clone(),
                selected,
                slot: next.slot,
                seq: self.seq,
                cancelled: None,
                ended: BTreeSet::new(),
            },
        );
        tier
    }
}
