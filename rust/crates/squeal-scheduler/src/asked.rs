//! Room for a group that somebody asked for (`squeal run <group>`). It starts
//! only when nothing else runs on this machine, so background work makes room
//! once and stays away until the group had its turn (032-574).
use super::*;

/// Starts of one request that never ran before background work stops waiting
/// for it. Another worktree can hold its claim again and again.
const LOST_STARTS: u8 = 3;

/// What asked files of one group need before they can start.
#[derive(Eq, Ord, PartialEq, PartialOrd)]
struct Need {
    group: u32,
    /// Nothing else may run on this machine.
    here: bool,
    /// Nothing else may run on this part's host.
    part: Option<u32>,
}

impl Need {
    fn blocked_by(&self, here: bool, part: u32) -> bool {
        (self.here && here) || self.part == Some(part)
    }

    fn blocked_by_run(&self, f: &Flight) -> bool {
        let here = !matches!(f.tier.allocation, Allocation::Remote(_));
        self.blocked_by(here, f.selected[&f.tier.files[0]].part)
    }

    fn blocked_by_file(&self, e: &Entry) -> bool {
        self.blocked_by(!e.work.remote(), e.work.part)
    }
}

/// The needs of every asked group that only a run in flight can still hold up.
/// Groups that wait for anything else are not in it, so nothing waits for them.
pub(super) struct Asked(BTreeSet<Need>);

impl Asked {
    /// Would this file's run take the room? Work that somebody waits for goes
    /// first in any case.
    pub fn holds(&self, e: &Entry) -> bool {
        !e.ahead() && self.0.iter().any(|n| n.blocked_by_file(e))
    }
}

impl Entry {
    /// An edit's work, or asked for by a named wait or `run --all`.
    fn ahead(&self) -> bool {
        self.first() || self.requested
    }

    pub(super) fn ask(&mut self) {
        self.requested = true;
        self.lost_starts = 0;
    }
}

impl Scheduler {
    pub(super) fn asked(&self, now: u64) -> Asked {
        let open = |e: &Entry| e.requested && e.lost_starts < LOST_STARTS;
        let groups: BTreeSet<_> = (self.pending().filter(|e| open(e)))
            .filter_map(|e| e.work.group)
            .collect();
        let mut needs = BTreeSet::new();
        for group in groups {
            let least = self.groups[&group].policy.workers_per_file;
            for e in self.ready(group, now) {
                let narrow = matches!(e.work.placement, Placement::Remote(Some(n)) if n < least);
                if open(e) && !narrow {
                    needs.insert(Need {
                        group,
                        here: !e.work.remote(),
                        part: e.work.alone.then_some(e.work.part),
                    });
                }
            }
        }
        Asked(needs)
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
                need.blocked_by_run(f)
                    && self.flights.values().all(|other| {
                        other.group() != Some(need.group)
                            && (!need.blocked_by_run(other) || gives_way(other))
                    })
                    && !(self.due(now)).any(|e| e.ahead() && need.blocked_by_file(e))
            })
    }
}
