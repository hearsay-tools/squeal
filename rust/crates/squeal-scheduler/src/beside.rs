//! The owner has a second instance for this lane, not another pool grant.
use super::*;
use plan::{Candidate, pick};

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

    /// A bounded edit pass beside a running batch. The caller only offers
    /// lanes with an independent adapter (Vitest). No backlog turn is spent.
    pub fn start_beside(&mut self, now: u64, batch: RunId) -> Option<Tier> {
        let held = self.flights.get(&batch)?;
        let lane = held.tier.lane;
        if !matches!(held.tier.kind, Kind::Batch | Kind::Slow)
            || held.cancelled.is_some()
            || held.tier.deadline.is_some_and(|d| d <= now)
            || held.selected.values().any(|w| w.slot.is_some())
            || self.dormant
            || self.hold.is_some_and(|until| until > now)
            || self.running().any(|t| t.lane == lane && t.id != batch)
        {
            return None;
        }
        let mut files: Vec<_> = self
            .pending()
            .filter(|e| e.work.lane == lane && e.work.slot.is_none() && e.work.group.is_none())
            .collect();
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
        files.retain(|e| {
            e.ready_at <= now
                && (e.origin == Origin::Edit
                    || e.batch
                        .is_some_and(|b| totals.get(&b).is_some_and(|&ms| ms <= 30_000)))
        });
        files.first()?;
        files.sort_unstable_by_key(|e| e.order());
        let selected = pick(&files, Kind::Edit, self.policy.tier_size);
        let next = Candidate::new(&selected, Kind::Edit, Allocation::Unleased);
        Some(self.begin(now, next, true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn work(path: u32) -> Work {
        Work::new(FileId { project: 0, path }, path.to_string(), 1, Lane(0))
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
        assert!(s.start_beside(1, held.id).is_none());
        let edit = s.start_beside(2, held.id).unwrap();
        assert_eq!(edit.files, [work(3).id, work(4).id]);
        assert_eq!(edit.kind, Kind::Edit);
        assert_eq!(edit.allocation, Allocation::Unleased);
        assert!(s.start_beside(4, held.id).is_none());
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
            let held = batch(&mut s);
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
            assert_eq!(s.start_beside(2, held.id).is_some(), allowed);
        }
    }

    #[test]
    fn warm_resume_requires_a_surviving_beside_and_respects_the_turn() {
        let mut s = Scheduler::new(Policy::new(1, 4, None));
        let held = batch(&mut s);
        s.enqueue(1, work(2), Origin::Edit);
        let edit = s.start_beside(1, held.id).unwrap();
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
}
