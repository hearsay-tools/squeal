//! Room for a group that somebody asked for (`squeal run <group>`). It starts
//! only when nothing else runs on this machine, so background work makes room
//! once and stays away until the group had its turn (032-574).
use super::*;

/// Starts of one request without a result before background work stops waiting
/// for it. Another worktree can hold its claim again and again.
const LOST_STARTS: u8 = 3;

/// What the next run of an asked group needs before it can start.
#[derive(Eq, Ord, PartialEq, PartialOrd)]
struct Need {
    group: u32,
    /// Nothing else may run on this machine.
    here: bool,
}

impl Need {
    fn blocked_by_run(&self, f: &Flight) -> bool {
        self.here && !matches!(f.tier.allocation, Allocation::Remote(_))
    }

    fn blocked_by_file(&self, e: &Entry) -> bool {
        self.here && !e.work.remote()
    }
}

/// The needs of every asked group that only a run in flight can still hold up.
/// Groups that wait for anything else are not in it, so nothing waits for them.
pub(super) struct Asked(BTreeSet<Need>);

impl Asked {
    pub fn has(&self, group: u32) -> bool {
        self.0.iter().any(|n| n.group == group)
    }

    /// Would this file's run take the room? Work that somebody waits for goes
    /// first in any case.
    pub fn holds(&self, e: &Entry) -> bool {
        !e.ahead() && self.0.iter().any(|n| n.blocked_by_file(e))
    }
}

/// The width of a run that goes to the remote machine as a whole.
pub(super) fn remote_width(files: &[&Entry]) -> Option<Option<usize>> {
    match files.first()?.work.placement {
        place @ Placement::Remote(width) => files
            .iter()
            .all(|e| e.work.placement == place)
            .then_some(width),
        Placement::Local => None,
    }
}

impl Entry {
    fn lost(&self) -> bool {
        self.lost_starts >= LOST_STARTS
    }

    /// An edit's work, or asked for by a named wait or `run --all`.
    fn ahead(&self) -> bool {
        self.first() || self.requested
    }

    pub(super) fn ask(&mut self) {
        self.wake();
        self.ask_again();
    }

    /// The same ask, for a key that moved since: its refused runs still count.
    pub(super) fn ask_again(&mut self) {
        self.explicit = true;
        self.requested = true;
        self.lost_starts = 0;
    }
}

impl Scheduler {
    /// Join a queued or running result without changing how it runs. A file
    /// that has ended still belongs to the run until its answer is saved.
    pub fn await_result(&mut self, id: FileId, key: &str) {
        if let Some(e) = self.files.get_mut(&id)
            && e.work.key == key
            && e.phase.goes_on(&[])
        {
            e.explicit = true;
        }
    }

    /// Would replaying an edit's first part put an explicit wait aside?
    pub fn has_request(&self) -> bool {
        self.files
            .values()
            .any(|e| e.explicit && e.phase.goes_on(&[]))
    }

    pub(super) fn asked(&self, now: u64) -> Asked {
        if self.files.indexed() || self.groups.is_empty() {
            return Asked(BTreeSet::new());
        }
        let groups: BTreeSet<_> = (self.pending().filter(|e| e.requested && !e.lost()))
            .filter_map(|e| e.work.group)
            .collect();
        let need = |group| {
            if self.groups[&group].slot_retry.is_some_and(|at| at > now) {
                return None;
            }
            // As if every run in flight had ended.
            let next = self.next_asked(group, &self.ready(group, now));
            next.first().filter(|e| !e.lost())?;
            Some(Need {
                group,
                here: !next.iter().all(|e| e.work.remote()),
            })
        };
        Asked(groups.into_iter().filter_map(need).collect())
    }

    /// The asked files among `free` that the group's next run takes. The start
    /// and the room that background work makes for it both ask here, so
    /// nothing waits for a file that will not be next. A file that cannot
    /// start does not keep the next one back, and one whose starts were lost
    /// goes last.
    pub(super) fn next_asked<'a>(&self, group: u32, free: &[&'a Entry]) -> Vec<&'a Entry> {
        let mut queue: Vec<_> = free.iter().copied().filter(|e| e.requested).collect();
        // Of the lost ones, the one tried least goes first.
        queue.sort_unstable_by_key(|e| (e.lost_starts.max(LOST_STARTS - 1), e.order()));
        let least = self.groups[&group].policy.workers_per_file;
        let limit = self.group_limit(group);
        (0..queue.len())
            .map(|at| {
                let first = &queue[at].work;
                let same = |e: &&Entry| e.work.lane == first.lane && e.work.part == first.part;
                let files = queue[at..].iter().copied().filter(same);
                files.take(limit).collect::<Vec<_>>()
            })
            .find(|files| remote_width(files).is_none_or(|w| w.is_none_or(|n| n >= least)))
            .unwrap_or_default()
    }

    /// Would an asked group start if this background run, and others like it,
    /// ended now? Only then is the run cut: a cut that makes no room for the
    /// group would be repeated at each new background run.
    pub(super) fn makes_room(&self, f: &Flight, now: u64) -> bool {
        let gives_way = |f: &Flight| {
            f.tier.kind == Kind::Backlog
                && !f.slot
                && !(f.tier.files.iter())
                    .any(|id| !f.ended.contains(id) && self.files.get(id).is_some_and(Entry::ahead))
        };
        !self.dormant
            && gives_way(f)
            && self.asked(now).0.iter().any(|need| {
                !self.waits_for_slot(need.group)
                    && need.blocked_by_run(f)
                    && self.flights.values().all(|other| {
                        other.group() != Some(need.group)
                            && (!need.blocked_by_run(other) || gives_way(other))
                    })
                    && !(self.due(now)).any(|e| e.ahead() && need.blocked_by_file(e))
            })
    }
}
