//! The owner has a second instance for this lane, not another pool grant.
use super::*;
use plan::{Candidate, pick};
use queue::Wake;

const HUNG_FLOOR_MS: u64 = 60_000;

impl Scheduler {
    /// A lane keeps its second instance while a named batch is queued or running.
    pub fn has_batch(&self, lane: Lane) -> bool {
        self.running()
            .any(|t| t.lane == lane && t.kind == Kind::Batch)
            || self.pending().any(|e| {
                e.work.lane == lane
                    && e.batch.is_some()
                    && e.work.group.is_none()
                    && e.work.slot.is_none()
            })
    }

    /// Is this tier the second one of its lane, on an instance of its own?
    pub fn is_beside(&self, run: RunId) -> bool {
        self.flights.get(&run).is_some_and(|f| f.beside)
    }

    /// A bounded edit pass beside a running batch, or beside a tier that has
    /// ended no file for far longer than its files take (TS `besideFiles`).
    /// Only a lane whose runner can cancel (Vitest) has the independent
    /// adapter it needs. An edit's spends no backlog turn. Idle names when a tier
    /// that holds up queued work will count as hung.
    ///
    /// Unlike TS, work nobody waits for goes beside a hung tier as an ordinary
    /// background tier with a grant, so one file does not leave the lane four
    /// files at a time until its deadline (032-777). Without a grant it is TS's.
    pub fn start_beside(&mut self, now: u64, mut grant: impl FnMut(Ask) -> Option<Grant>) -> Step {
        let mut wake = Wake::default();
        if self.dormant || self.hold.is_some_and(|until| until > now) {
            return Step::Idle(None);
        }
        let held: Vec<_> = self.flights.keys().copied().collect();
        for id in held {
            if let Some(next) = self.beside(now, id, &mut grant, &mut wake) {
                return Step::Start(self.begin(now, next, true));
            }
        }
        Step::Idle(wake.0)
    }

    fn beside(
        &self,
        now: u64,
        id: RunId,
        grant: &mut impl FnMut(Ask) -> Option<Grant>,
        wake: &mut Wake,
    ) -> Option<Candidate> {
        let held = &self.flights[&id];
        let lane = held.tier.lane;
        if held.beside
            || held.cancelled.is_some()
            || held.tier.deadline.is_some_and(|d| d <= now)
            || held.group().is_some()
            || held.selected.values().any(|w| w.slot.is_some())
            || self
                .flights
                .iter()
                .any(|(other, f)| f.tier.lane == lane && *other != id && f.group().is_none())
        {
            return None;
        }
        let mut files: Vec<_> = self
            .pending()
            .filter(|e| e.work.lane == lane && e.work.slot.is_none() && e.work.group.is_none())
            .collect();
        files.first()?;
        let hung = held.hung_at().is_some_and(|at| {
            if at > now {
                wake.at(at);
            }
            at <= now
        });
        if !hung && held.tier.kind != Kind::Batch {
            return None;
        }
        // A later named wait can join only if its whole queued batch fits
        // 30 file-seconds. An edit keeps its rank, even in the held batch.
        let mut totals = BTreeMap::<u64, u64>::new();
        for entry in &files {
            if let Some(rank) = entry.batch {
                let total = totals.entry(rank).or_default();
                *total = total.saturating_add(entry.work.duration_ms.unwrap_or(u64::MAX));
            }
        }
        for id in &held.tier.files {
            if let Some(rank) = self.files.get(id).and_then(|e| e.batch) {
                totals.remove(&rank);
            }
        }
        let asked = self.asked(now);
        files.retain(|e| {
            e.ready_at <= now
                && !asked.holds(e)
                && (hung
                    || e.origin == Origin::Edit
                    || e.batch
                        .is_some_and(|b| totals.get(&b).is_some_and(|&ms| ms <= 30_000)))
        });
        files.first()?;
        files.sort_unstable_by_key(|e| e.order());
        if hung && !files[0].first() {
            let mut waits = false;
            let mut ask = |ask| {
                let offer = grant(ask);
                waits |= offer.is_some_and(|g| g.wait);
                offer
            };
            let next = self.fast(now, &mut ask, wake, Some(&held.tier));
            // The pool's first answer can still be on its way.
            if next.is_some() || waits {
                return next;
            }
        }
        let selected = pick(&files, Kind::Edit, self.policy.tier_size);
        Some(Candidate::new(&selected, Kind::Edit, Allocation::Unleased))
    }
}

impl Flight {
    /// When this tier no longer holds its lane (TS `overrunAt`): no file of it
    /// has ended for ten times what each remaining one last took, and at least
    /// a minute. An unknown file gets a minute past the tier's longest one.
    pub(super) fn hung_at(&self) -> Option<u64> {
        let known = |id: &FileId| self.selected[id].duration_ms;
        let longest = self.tier.files.iter().filter_map(known).max().unwrap_or(0);
        let left = self.tier.files.iter().filter(|id| !self.ended.contains(id));
        let after = left.map(|id| match known(id) {
            Some(ms) => ms.saturating_mul(10).max(HUNG_FLOOR_MS),
            None => longest.saturating_add(HUNG_FLOOR_MS),
        });
        Some(self.progress.saturating_add(after.max()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn work(path: u32) -> Work {
        Work::new(FileId { project: 0, path }, path.to_string(), 1, Lane(0))
    }
    fn beside(s: &mut Scheduler, now: u64) -> Option<Tier> {
        match s.start_beside(now, |_| None) {
            Step::Start(t) => Some(t),
            _ => None,
        }
    }
    fn batch(s: &mut Scheduler) -> Tier {
        s.enqueue(0, work(0), Origin::Backlog);
        s.enqueue(0, work(1), Origin::Backlog);
        s.promote(0, &[work(0).id], 100);
        let Step::Start(t) = s.step(0, |_| None) else {
            panic!()
        };
        assert_eq!(t.kind, Kind::Batch);
        t
    }
    #[test]
    fn one_edit_pass_respects_key_barriers_width_and_backlog_turn() {
        let mut s = Scheduler::new(Policy::new(2, 4, None));
        let held = batch(&mut s);
        for n in 2..6 {
            s.enqueue(1, work(n), Origin::Edit);
        }
        s.defer(work(2).id, "2", 4);
        s.hold_until(Some(2));
        assert!(beside(&mut s, 1).is_none());
        let edit = beside(&mut s, 2).unwrap();
        assert_eq!(edit.files, [work(3).id, work(4).id]);
        assert_eq!(edit.kind, Kind::Edit);
        assert_eq!(edit.allocation, Allocation::Unleased);
        assert!(beside(&mut s, 4).is_none());
        s.finish(edit.id, End::Lost, []);
        assert_eq!(s.running().next(), Some(&held));
        s.finish(held.id, End::Completed, []);
        let Step::Start(turn) = s.step(4, |_| Some(Grant::local(1))) else {
            panic!()
        };
        assert_eq!(turn.kind, Kind::Turn);
    }
    #[test]
    fn only_a_small_known_later_batch_can_join_without_an_edit() {
        for (ms, allowed) in [(Some(15_000), true), (Some(15_001), false), (None, false)] {
            let mut s = Scheduler::new(Policy::new(2, 4, None));
            batch(&mut s);
            for n in 2..4 {
                s.enqueue(
                    1,
                    Work {
                        duration_ms: ms,
                        ..work(n)
                    },
                    Origin::Backlog,
                );
            }
            s.promote(1, &[work(2).id, work(3).id], 100);
            assert_eq!(beside(&mut s, 2).is_some(), allowed);
        }
    }

    #[test]
    fn warm_resume_requires_a_surviving_beside_and_respects_the_turn() {
        let mut s = Scheduler::new(Policy::new(1, 4, None));
        let held = batch(&mut s);
        s.enqueue(1, work(2), Origin::Edit);
        let edit = beside(&mut s, 1).unwrap();
        let grant = |_: Ask| Some(Grant::local(1));
        s.enqueue(2, work(3), Origin::Backlog);
        s.promote(2, &[work(3).id], 100);
        assert!(matches!(
            s.start_batch_while_beside(2, edit.id, grant),
            Step::Idle(_)
        ));
        s.finish(held.id, End::Completed, [(work(0).id, Report::Accepted)]);
        // A backlog turn is due. It cannot run concurrently, or be skipped.
        assert!(matches!(
            s.start_batch_while_beside(2, edit.id, grant),
            Step::Idle(_)
        ));
        s.forget(work(1).id);
        s.defer(work(3).id, "3", 5);
        assert!(matches!(
            s.start_batch_while_beside(3, edit.id, grant),
            Step::Idle(Some(5))
        ));
        let Step::Start(next) = s.start_batch_while_beside(5, edit.id, grant) else {
            panic!()
        };
        assert_eq!(next.kind, Kind::Batch);
        assert_eq!(next.files, [work(3).id]);
        assert_eq!(next.allocation, Allocation::Local(1));
        assert!(s.has_batch(next.lane));
        s.finish(next.id, End::Completed, [(work(3).id, Report::Accepted)]);
        assert!(!s.has_batch(next.lane));
        s.finish(edit.id, End::Completed, [(work(2).id, Report::Accepted)]);
        s.enqueue(6, work(4), Origin::Edit);
        let Step::Start(ordinary) = s.step(6, grant) else {
            panic!()
        };
        s.enqueue(6, work(5), Origin::Backlog);
        s.promote(6, &[work(5).id], 100);
        assert!(matches!(
            s.start_batch_while_beside(6, ordinary.id, grant),
            Step::Idle(_)
        ));
    }

    /// A tier of four whose files last took 7 s. In a backlog one never ran.
    fn hung(kind: Origin) -> (Scheduler, Tier) {
        let mut s = Scheduler::new(Policy::new(4, 4, None));
        for n in 0..4 {
            let mut w = work(n);
            w.duration_ms = (n < 3 || kind == Origin::Edit).then_some(7_000);
            s.enqueue(0, w, kind);
        }
        let Step::Start(held) = s.step(0, |_| Some(Grant::local(4))) else {
            panic!()
        };
        s.enqueue(1, work(9), Origin::Backlog);
        (s, held)
    }

    #[test]
    fn a_hung_tier_lets_any_queued_file_run_beside_it() {
        for (kind, at) in [(Origin::Edit, 75_000), (Origin::Backlog, 72_000)] {
            let (mut s, held) = hung(kind);
            assert_eq!(s.start_beside(1, |_| None), Step::Idle(Some(70_000)));
            // A file that ends is progress. The unknown one gets the longest
            // known time and a minute.
            for n in 0..3 {
                s.file_ended(5_000, held.id, work(n).id);
            }
            assert_eq!(s.start_beside(70_000, |_| None), Step::Idle(Some(at)));
            let next = beside(&mut s, at).unwrap();
            assert_eq!(
                (next.kind, &next.files[..]),
                (Kind::Edit, &[work(9).id][..])
            );
            assert!(s.is_beside(next.id) && !s.is_beside(held.id));
            // Two instances at most, also once the second one hangs.
            s.enqueue(80_000, work(10), Origin::Edit);
            assert!(beside(&mut s, 900_000).is_none());
            s.finish(held.id, End::Lost, []);
            assert!(beside(&mut s, 900_000).is_none());
        }
    }

    #[test]
    fn beside_a_hung_tier_the_background_goes_on_in_full_batches() {
        let (mut s, held) = hung(Origin::Backlog);
        s.policy.backlog_size = 200;
        for n in 10..40 {
            s.enqueue(1, work(n), Origin::Backlog);
        }
        // A turn that is due is one tier of four, not all of them.
        s.turns.batch_turn = true;
        let four = |_: Ask| Some(Grant::local(4));
        let Step::Start(turn) = s.start_beside(70_000, four) else {
            panic!()
        };
        assert_eq!((turn.kind, turn.files.len()), (Kind::Turn, 4));
        s.finish(turn.id, End::Completed, []);
        // The pool has not answered yet: the batch waits for it.
        let unanswered = |_: Ask| {
            Some(Grant {
                wait: true,
                ..Grant::local(0)
            })
        };
        assert!(matches!(
            s.start_beside(70_000, unanswered),
            Step::Idle(Some(_))
        ));
        let Step::Start(next) = s.start_beside(70_000, four) else {
            panic!()
        };
        assert_eq!((next.kind, next.files.len()), (Kind::Backlog, 27));
        assert_eq!(next.allocation, Allocation::Local(4));
        assert!(s.is_beside(next.id));
        // An edit cuts them both, as it cuts any background run.
        s.enqueue(70_001, work(50), Origin::Edit);
        let mut cut = vec![];
        while let Step::Cancel(id, Cancel::Backlog) = s.step(70_001, four) {
            cut.push(id);
        }
        assert_eq!(cut, [held.id, next.id]);
        s.finish(next.id, End::Cancelled, []);
        s.finish(held.id, End::Cancelled, []);
        let Step::Start(edit) = s.step(70_002, |_| None) else {
            panic!()
        };
        assert_eq!((edit.kind, edit.files[0]), (Kind::Edit, work(50).id));
        // It takes other quick files along, but not what hung.
        assert!(edit.files.iter().all(|f| f.path >= 13), "{edit:?}");
    }

    #[test]
    fn beside_a_hung_tier_an_edit_needs_no_grant() {
        let (mut s, _) = hung(Origin::Edit);
        s.enqueue(2, work(50), Origin::Edit);
        let Step::Start(next) = s.start_beside(70_000, |_| panic!("asked")) else {
            panic!()
        };
        assert_eq!((next.kind, next.files[0]), (Kind::Edit, work(50).id));
    }

    #[test]
    fn a_hung_tier_of_a_slot_runner_a_group_or_a_cut_run_opens_nothing() {
        let mut s = Scheduler::new(Policy::new(1, 4, None));
        for n in 0..2 {
            let mut w = work(n);
            w.slot = Some(1);
            s.enqueue(0, w, Origin::Edit);
        }
        assert!(matches!(s.step(0, |_| None), Step::Start(_)));
        assert_eq!(s.start_beside(900_000, |_| None), Step::Idle(None));

        let (mut s, held) = hung(Origin::Backlog);
        s.enqueue(1, work(5), Origin::Edit);
        assert_eq!(s.step(1, |_| None), Step::Cancel(held.id, Cancel::Backlog));
        assert_eq!(s.start_beside(900_000, |_| None), Step::Idle(None));
    }
}
