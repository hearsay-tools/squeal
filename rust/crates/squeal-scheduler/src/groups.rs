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
        }
    }
}

pub(super) struct GroupState {
    policy: Group,
    overloaded: bool,
    deferred: Option<u64>,
    spent: u64,
}

impl GroupState {
    pub fn charge(&mut self, now: u64) {
        if let Some(from) = self.deferred.take() {
            self.spent = self.spent.saturating_add(now.saturating_sub(from));
        }
    }

    fn moment(&self, now: u64, idle: bool, revision: Option<u64>, wake: &mut Wake) -> bool {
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

    pub fn set_idle(&mut self, idle: bool) {
        self.idle = idle;
    }

    /// Every revision, even if no key changed, moves continuous quiet.
    pub fn note_revision(&mut self, at: u64) {
        self.revision_at = Some(at);
    }

    /// A narrow explicit ask. A re-key invalidates it.
    pub fn request(&mut self, id: FileId, key: &str) -> bool {
        let Some(entry) = self.files.get_mut(&id) else {
            return false;
        };
        if entry.phase != Phase::Queued || entry.work.key != key {
            return false;
        }
        entry.requested = true;
        true
    }

    /// Commit asks open the moment at this key only. Unlike a human request
    /// they do not bypass the group's load guard or capacity budget.
    pub fn ask_commit(&mut self, id: FileId, key: &str) {
        if let Some(entry) = self.files.get_mut(&id)
            && entry.work.key == key
            && matches!(entry.phase, Phase::Queued | Phase::Running(_))
            && entry
                .work
                .group
                .is_some_and(|g| self.groups[&g].policy.moment == Moment::Commit)
        {
            entry.commit_asked = true;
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

    pub(super) fn slow(
        &mut self,
        now: u64,
        grant: &mut impl FnMut(Ask) -> Option<Grant>,
        wake: &mut Wake,
    ) -> Option<Candidate> {
        let fast = self.pending().any(|e| e.work.group.is_none())
            || self.flights.values().any(|f| f.group().is_none());
        // An asked slow file goes beside the backlog, as in the stable, but this
        // machine does not take both: see NOTES, "Lanes and slots" (032-551).
        let local = |group| {
            self.flights.values().any(|f| {
                f.group().is_some() == group && !matches!(f.tier.allocation, Allocation::Remote(_))
            })
        };
        // Nor an asked one beside another group's: it runs without a permit.
        let (here, grouped) = (local(false), local(true));
        let edits = self.pending().any(|e| e.work.group.is_none() && e.first())
            || self
                .running()
                .any(|t| matches!(t.kind, Kind::Edit | Kind::Batch));
        for id in self.groups.keys().copied().collect::<Vec<_>>() {
            if self.flights.values().any(|f| f.group() == Some(id)) {
                continue;
            }
            let group = &self.groups[&id];
            if group
                .policy
                .after
                .iter()
                .any(|&other| self.holds_followers(other))
            {
                continue;
            }
            let mut queue: Vec<_> = self
                .files
                .values()
                .filter(|e| e.phase == Phase::Queued && e.work.group == Some(id))
                .collect();
            if queue.is_empty() {
                self.groups.get_mut(&id).unwrap().spent = 0;
                continue;
            }
            queue.retain(|e| {
                let waits = edits || (fast && !e.requested) || (here && !e.work.remote());
                e.ready_at <= now && !(group.policy.after_fast && waits)
            });
            if queue.is_empty() {
                continue;
            }
            let explicit = queue.iter().any(|e| e.requested);
            if explicit {
                queue.retain(|e| e.requested && (!grouped || e.work.remote()));
            } else if !group.moment(now, self.idle, self.revision_at, wake) {
                queue.retain(|e| e.commit_asked);
            }
            queue.sort_unstable_by_key(|e| e.order());
            let Some(first) = queue.first() else {
                continue;
            };
            if self.occupied(&first.work) {
                continue;
            }
            let lane = first.work.lane;
            let part = first.work.part;
            let group = self.groups.get_mut(&id).unwrap();
            let left = group
                .policy
                .max_defer_ms
                .unwrap_or(0)
                .saturating_sub(group.spent);
            if !explicit && group.overloaded && left > 0 {
                group.deferred = Some(now);
                wake.at(now.saturating_add(RECHECK.min(left)));
                continue;
            }
            let limit = if fast || group.overloaded {
                1
            } else {
                group.policy.max_parallel
            };
            queue.retain(|e| e.work.lane == lane && e.work.part == part);
            queue.truncate(limit);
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
                ..PoolAsk::of(Kind::Slow)
            };
            let want = queue.len().saturating_mul(least);
            let allocation = if let Placement::Remote(width) = queue[0].work.placement
                && queue
                    .iter()
                    .all(|e| e.work.placement == Placement::Remote(width))
            {
                if let Some(workers) = width {
                    if workers < least {
                        wake.at(now.saturating_add(RECHECK));
                        continue;
                    }
                    queue.truncate(workers / least);
                }
                Allocation::Remote(width)
            } else if explicit {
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
            let mut next = Candidate::new(&queue, Kind::Slow, allocation);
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
