//! 032-1076. An edit cuts a background run as soon as its files are known, and
//! not only when their new keys are. The listing that makes those takes long
//! beside a run whose tests write into the worktree. And runs that are cut
//! again and again still end their files some day.
use super::*;

/// So many background runs in a row were cut before a file of them had a result.
const FRUITLESS: u8 = 3;

impl Scheduler {
    /// An edit reaches files of this lane, and their new keys follow. Whether
    /// this run gives way now, which is as `preempt` decides when they are queued.
    pub fn edit_comes(&mut self, now: u64, run: RunId, lane: Lane) -> bool {
        let gives_way = self.hold.is_none()
            && self.flights.get(&run).is_some_and(|f| {
                f.tier.kind == Kind::Backlog
                    && f.tier.lane == lane
                    && f.cancelled.is_none()
                    && !f.slot
                    && f.ended.len() < f.tier.files.len()
                    && !self.spares(f, now)
            });
        if gives_way {
            self.record_cancel(now, run, Cancel::Backlog);
        }
        gives_way
    }

    /// Whether an edit leaves this run alone until one of its files has ended.
    /// A test that writes a file that others read looks like an edit in each run.
    pub(super) fn spares(&self, f: &Flight, now: u64) -> bool {
        f.ended.is_empty()
            && f.hung_at().is_none_or(|at| at > now)
            && (self.fruitless.get(&f.tier.lane)).is_some_and(|&n| n >= FRUITLESS)
    }

    /// A change while no such run was open is somebody's edit. Then the runs
    /// before it say nothing about the next ones.
    pub(super) fn note_edit(&mut self) {
        let background = |f: &Flight| f.tier.kind == Kind::Backlog;
        if !self.flights.values().any(background) {
            self.fruitless.clear();
        }
    }

    pub(super) fn note_end(&mut self, f: &Flight, accepted: bool) {
        if f.tier.kind != Kind::Backlog {
            return;
        }
        if accepted {
            self.fruitless.remove(&f.tier.lane);
        } else if f.cancelled == Some(Cancel::Backlog) {
            let runs = self.fruitless.entry(f.tier.lane).or_default();
            *runs = runs.saturating_add(1);
        }
    }
}
