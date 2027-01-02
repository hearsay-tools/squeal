//! Group lanes: policy triggers, ordering and load budgets. No host reads.
use super::*;
use plan::Candidate;
use queue::Wake;

const RECHECK: u64 = 15_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Moment {
    Edit { quiet_ms: u64 },
    Pause,
    Stop,
    Commit,
    Manual,
}

#[derive(Clone, Debug)]
pub struct Group {
    pub moment: Moment,
    pub max_parallel: usize,
    pub workers_per_file: usize,
    pub max_defer_ms: Option<u64>,
    pub after_fast: bool,
    pub after: Vec<u32>,
    /// A `"low"` priority group: its tiers ask the host's slow lane (TS
    /// `poolLaneOf`, 019 D3). The caller sets it from the group's priority.
    pub low: bool,
    /// An edit may cut its run, as it cuts a run of its own (TS `tierKindOf`): a
    /// named check whose priority is not `"low"`. The caller sets it.
    pub cuts: bool,
    /// An edit's files of it ask for no place in the pool, as an edit's run has
    /// none (TS `ungated`). The caller sets it.
    pub ungated: bool,
}

impl Group {
    pub fn slow(moment: Moment, max_parallel: usize) -> Self {
        Self {
            moment,
            max_parallel,
            workers_per_file: 1,
            max_defer_ms: None,
            after_fast: true,
            after: Vec::new(),
            low: false,
            cuts: false,
            ungated: false,
        }
    }
}

pub(super) struct GroupState {
    pub(super) policy: Group,
    overloaded: bool,
    deferred: Option<u64>,
    pub(super) slot_retry: Option<u64>,
    pub(super) spent: u64,
}

impl GroupState {
    pub fn charge(&mut self, now: u64) {
        if let Some(from) = self.deferred.take() {
            self.spent = self.spent.saturating_add(now.saturating_sub(from));
        }
    }

    /// What an edit queues here starts as soon as there is room.
    pub(super) fn at_edit(&self) -> bool {
        matches!(self.policy.moment, Moment::Edit { .. })
    }

    fn pauses(&self) -> bool {
        matches!(self.policy.moment, Moment::Pause | Moment::Stop)
    }

    fn moment(&self, now: u64, idle: Option<bool>, revision: Option<u64>, wake: &mut Wake) -> bool {
        match self.policy.moment {
            Moment::Edit { quiet_ms } => {
                if let Some(at) = revision
                    && at.saturating_add(quiet_ms) > now
                {
                    wake.at(at.saturating_add(quiet_ms));
                    return false;
                }
                true
            }
            Moment::Pause | Moment::Stop => {
                let idle = idle == Some(true);
                if !idle {
                    wake.at(now.saturating_add(RECHECK));
                }
                idle
            }
            Moment::Commit | Moment::Manual => false,
        }
    }
}

impl Scheduler {
    /// Install resolved slow/group policy before enqueueing its files.
    pub fn configure_group(&mut self, id: u32, policy: Group) {
        assert!(policy.max_parallel > 0 && policy.workers_per_file > 0);
        self.groups.insert(
            id,
            GroupState {
                policy,
                overloaded: false,
                deferred: None,
                slot_retry: None,
                spent: 0,
            },
        );
    }

    pub fn set_overloaded(&mut self, group: u32, overloaded: bool) {
        self.groups
            .get_mut(&group)
            .expect("unconfigured group")
            .overloaded = overloaded;
    }

    /// Is no agent in a turn? None: the caller does not know now.
    pub fn set_idle(&mut self, idle: impl Into<Option<bool>>) {
        self.idle = idle.into();
        self.asks_idle.set(false);
    }

    /// A group at `pause` or `stop` has files to start and `idle` is not known.
    pub fn asks_idle(&self) -> bool {
        self.asks_idle.get()
    }

    /// Every revision, even if no key changed, moves continuous quiet.
    pub fn note_revision(&mut self, at: u64) {
        self.note_changes(at, true, BTreeSet::new());
    }

    /// `after`: it was made after the last broken setup ended. `repaired`: the
    /// projects whose global setup starts with a file that changed.
    pub fn note_changes(&mut self, at: u64, after: bool, repaired: BTreeSet<u32>) {
        self.revision_at = Some(at);
        self.note_edit();
        self.change_setups(after, repaired);
    }

    /// Does this broken setup start again by itself when the open run ends?
    pub fn starts_again(&self, project: u32) -> bool {
        let starts = self.again.get(&project).copied().unwrap_or_default();
        self.repaired.contains(&project) && starts < setup::IN_A_ROW
    }

    /// A narrow explicit ask. A re-key invalidates it.
    pub fn request(&mut self, id: FileId, key: &str) -> bool {
        let Some(entry) = self.files.get_mut(&id) else {
            return false;
        };
        let waits = entry.phase == Phase::Queued || entry.rest.is_some();
        if !waits || entry.work.key != key {
            return false;
        }
        entry.ask();
        self.again.remove(&id.project);
        true
    }

    /// `request` once more, for an ask that follows its file to a new key. It
    /// ends no rest, so a test that moves its own key does not run for ever.
    pub fn request_again(&mut self, id: FileId, key: &str) -> bool {
        let entry = self.files.get_mut(&id);
        let queued = entry.filter(|e| e.phase == Phase::Queued && e.work.key == key);
        queued.map(Entry::ask_again).is_some()
    }

    /// Commit asks open the moment at this key only. Unlike a human request
    /// they do not bypass the group's load guard or capacity budget.
    pub fn ask_commit(&mut self, id: FileId, key: &str) {
        if let Some(entry) = self.files.get_mut(&id)
            && entry.work.key == key
            && (entry.rest.is_some() || matches!(entry.phase, Phase::Queued | Phase::Running(_)))
            && entry
                .work
                .group
                .is_some_and(|g| self.groups[&g].policy.moment == Moment::Commit)
        {
            entry.end_rest();
            entry.commit_asked = true;
            entry.explicit = true;
        }
    }

    /// Queued in a group whose moment is not an edit's, with no request or
    /// commit ask open: only that moment or its group's run starts it, so a
    /// named wait cannot hold for it (TS `pauseOnlyIds`, 019 D6).
    pub fn awaits_moment(&self, id: FileId) -> bool {
        self.files.get(&id).is_some_and(|e| {
            e.phase == Phase::Queued
                && !e.requested
                && !e.commit_asked
                && e.work
                    .group
                    .is_some_and(|g| !matches!(self.groups[&g].policy.moment, Moment::Edit { .. }))
        })
    }

    pub fn commit_asked(&self, id: FileId, key: &str) -> bool {
        self.files.get(&id).is_some_and(|e| {
            e.commit_asked
                && e.work.key == key
                && matches!(e.phase, Phase::Queued | Phase::Running(_))
        })
    }

    fn holds_followers(&self, id: u32) -> bool {
        self.flights.values().any(|f| f.group() == Some(id))
            || self.pending().any(|e| {
                e.work.group == Some(id)
                    && (e.requested
                        || e.commit_asked
                        || !matches!(
                            self.groups[&id].policy.moment,
                            Moment::Manual | Moment::Commit
                        ))
            })
    }

    /// Does a group that it comes after still have work?
    fn follows(&self, id: u32) -> bool {
        let after = &self.groups[&id].policy.after;
        after.iter().any(|&other| self.holds_followers(other))
    }

    /// The group's queued files that only its trigger, a permit or a run in
    /// flight can still hold up. What an asked group may expect reads the
    /// same list.
    pub(super) fn ready(&self, id: u32, now: u64) -> Vec<&Entry> {
        if self.follows(id) {
            return vec![];
        }
        let free = |e: &&Entry| !self.groups_held || e.work.remote();
        let mut queue: Vec<_> = self
            .pending()
            .filter(|e| e.work.group == Some(id) && e.ready_at <= now)
            .filter(free)
            .collect();
        if self.groups[&id].policy.after_fast && !queue.is_empty() {
            let edits = self.pending().any(|e| e.work.group.is_none() && e.first())
                || (self.running()).any(|t| matches!(t.kind, Kind::Edit | Kind::Batch));
            let fast = self.fast_open();
            queue.retain(|e| !edits && (!fast || e.requested));
        }
        queue
    }

    /// Is any work outside the groups queued or running?
    fn fast_open(&self) -> bool {
        self.pending().any(|e| e.work.group.is_none())
            || self.flights.values().any(|f| f.group().is_none())
    }

    /// The most files one run of the group takes now.
    pub(super) fn group_limit(&self, id: u32) -> usize {
        let group = &self.groups[&id];
        if group.overloaded || self.fast_open() {
            1
        } else {
            group.policy.max_parallel
        }
    }

    /// The check whose next batch goes on in the runner process of this run: a
    /// named one of normal priority (TS `LaneInstance`). None for other runs.
    pub fn keeps_process(&self, run: RunId) -> Option<u32> {
        let f = self.flights.get(&run)?;
        let group = f.group().filter(|_| f.tier.kind == Kind::Slow)?;
        self.groups[&group].policy.cuts.then_some(group)
    }

    /// May another batch of this group follow now? Not for files that only an
    /// ask, a commit or the next pause starts.
    pub fn goes_on(&self, id: u32) -> bool {
        let group = &self.groups[&id];
        let open = match group.policy.moment {
            Moment::Edit { .. } => !group.overloaded,
            // None: the caller is asked for it, and answers soon.
            Moment::Pause | Moment::Stop => !group.overloaded && self.idle != Some(false),
            Moment::Commit | Moment::Manual => false,
        };
        let mut files = self.pending().filter(|e| e.work.group == Some(id));
        files.any(|e| open || e.requested || e.commit_asked)
    }

    /// While the last runner process of a group still ends, no group starts one
    /// here: a global setup can hold what the next one needs. Nothing else
    /// waits for that, and no room is made for such a group. True: it changed.
    pub fn hold_groups(&mut self, held: bool) -> bool {
        std::mem::replace(&mut self.groups_held, held) != held
    }

    /// One retry clock for a whole group, not one for every file.
    pub fn waits_for_slot(&self, id: u32) -> bool {
        self.groups.get(&id).is_some_and(|g| g.slot_retry.is_some())
    }

    pub(super) fn slow(
        &mut self,
        now: u64,
        grant: &mut impl FnMut(Ask) -> Option<Grant>,
        wake: &mut Wake,
        slots: &mut impl FnMut(u32, usize, &[FileId]) -> usize,
    ) -> Option<Candidate> {
        // An asked group starts without a permit. The stable starts it beside
        // anything, this machine only when it runs nothing else, and then no
        // other group: see NOTES, "Lanes and slots" (032-551).
        let here = (self.running()).any(|t| !matches!(t.allocation, Allocation::Remote(_)));
        let asked = (self.running()).any(|t| {
            t.kind == Kind::Slow && t.pool.explicit && t.allocation == Allocation::Unleased
        });
        // Background work waits for these groups, so no other one goes before.
        let waited = self.asked(now);
        let mut ids: Vec<_> = self.groups.keys().copied().collect();
        ids.sort_by_key(|&id| !waited.has(id));
        for id in ids {
            if self.flights.values().any(|f| f.group() == Some(id)) {
                continue;
            }
            let none = !self.pending().any(|e| e.work.group == Some(id));
            if none {
                self.groups.get_mut(&id).unwrap().slot_retry = None;
            } else if let Some(at) = self.groups[&id].slot_retry
                && at > now
            {
                wake.at(at);
                continue;
            }
            if none && !self.follows(id) {
                self.groups.get_mut(&id).unwrap().spent = 0;
                continue;
            }
            let mut queue = self.ready(id, now);
            if queue.is_empty() {
                continue;
            }
            let group = &self.groups[&id];
            let explicit = queue.iter().any(|e| e.requested);
            let held = if explicit { here } else { asked };
            queue.retain(|e| !held || e.work.remote());
            if explicit {
                let next = self.next_asked(id, &queue);
                if next.is_empty() && !queue.is_empty() {
                    wake.at(now.saturating_add(RECHECK));
                }
                queue = next;
            } else {
                if self.idle.is_none() && group.pauses() {
                    self.asks_idle.set(true);
                }
                if !group.moment(now, self.idle, self.revision_at, wake) {
                    queue.retain(|e| e.commit_asked);
                }
                queue.sort_unstable_by_key(|e| e.order());
            }
            let Some(first) = queue.first() else {
                continue;
            };
            let lane = first.work.lane;
            let part = first.work.part;
            let left = group
                .policy
                .max_defer_ms
                .unwrap_or(0)
                .saturating_sub(group.spent);
            if !explicit && group.overloaded && left > 0 {
                self.groups.get_mut(&id).unwrap().deferred = Some(now);
                wake.at(now.saturating_add(RECHECK.min(left)));
                continue;
            }
            queue.retain(|e| e.work.lane == lane && e.work.part == part);
            // The rest of the check is the background's, and waits for a place.
            let ungated = !explicit && group.policy.ungated && queue[0].edits();
            if ungated {
                queue.retain(|e| e.edits());
            }
            queue.truncate(self.group_limit(id));
            let least = group.policy.workers_per_file;
            // 365: the host lane and exemption ride with the tier to a
            // return. Width inputs (`workers_per_file` as a floor) unchanged.
            let pool = PoolAsk {
                lane: if group.policy.low {
                    capacity::host::Lane::Slow
                } else {
                    capacity::host::Lane::Fast
                },
                explicit,
                group: Some(id),
                ..PoolAsk::of(Kind::Slow)
            };
            let want = queue.len().saturating_mul(least);
            let allocation = if let Some(width) = asked::remote_width(&queue) {
                if let Some(workers) = width {
                    if workers < least {
                        wake.at(now.saturating_add(RECHECK));
                        continue;
                    }
                    queue.truncate(workers / least);
                }
                Allocation::Remote(width)
            } else if explicit || ungated {
                Allocation::Unleased
            } else {
                let ask = Ask {
                    lane,
                    kind: Kind::Slow,
                    want,
                    least,
                    pool,
                };
                let Some(g) = grant(ask).filter(|g| g.workers >= least) else {
                    wake.at(now.saturating_add(RECHECK));
                    continue;
                };
                queue.truncate(g.workers / least);
                Allocation::Local(queue.len() * least)
            };
            let files: Vec<_> = queue.iter().map(|e| e.work.id).collect();
            let count = slots(id, group.policy.max_parallel, &files);
            if count == 0 {
                self.groups.get_mut(&id).unwrap().slot_retry = Some(now.saturating_add(1_000));
                // Reconsider background work that made room for an asked group.
                wake.at(now);
                continue;
            }
            queue.truncate(count);
            let allocation = match allocation {
                Allocation::Local(_) => Allocation::Local(queue.len() * least),
                other => other,
            };
            let mut next = Candidate::new(&queue, Kind::Slow, allocation);
            self.groups.get_mut(&id).unwrap().slot_retry = None;
            next.pool = pool;
            return Some(next);
        }
        None
    }
}

impl Flight {
    pub(super) fn group(&self) -> Option<u32> {
        self.selected[&self.tier.files[0]].group
    }
}
