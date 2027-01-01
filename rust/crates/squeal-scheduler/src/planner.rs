//! 032-1401. A worktree that waits for the pool asks it again every 25 ms
//! (`capacity/NOTES.md`): no release tells it of room. Only the question has to
//! be asked that often. The plan behind it walks the whole queue, and while
//! nothing in the scheduler changes it ends in the same question.
//!
//! So a refused question is kept with its answers, and the next turn puts it
//! word for word, in the same order, so the pool hears what it always heard.
//! Only another answer, or the time that the plan itself named, makes a plan.
use super::*;
use std::ops::{Deref, DerefMut};

/// A scheduler with the question that was refused last. Whoever gets at the
/// scheduler to change it (`DerefMut`) drops that question, so no change can
/// forget to. What changes nothing that a plan reads has a method here.
pub struct Planner {
    scheduler: Scheduler,
    refused: Option<Refused>,
    plans: u64,
}

struct Refused {
    /// Until then a plan depends on no clock.
    until: u64,
    asked: Vec<(Ask, Option<Grant>)>,
}

impl Planner {
    pub fn new(scheduler: Scheduler) -> Self {
        Self {
            scheduler,
            refused: None,
            plans: 0,
        }
    }

    /// `Scheduler::step_with_slots`, or only its question again.
    pub fn plan(
        &mut self,
        now: u64,
        mut grant: impl FnMut(Ask) -> Option<Grant>,
        slots: impl FnMut(u32, usize, &[FileId]) -> usize,
    ) -> Step {
        let mut asked = vec![];
        if let Some(refused) = self.refused.take().filter(|r| r.until > now) {
            let same = refused.asked.iter().all(|&(ask, before)| {
                let answer = grant(ask);
                asked.push((ask, answer));
                answer == before
            });
            if same {
                let until = refused.until;
                self.refused = Some(refused);
                return Step::Idle(Some(until));
            }
        }
        self.plans += 1;
        // What this turn has asked already is not asked twice.
        let mut told = std::mem::take(&mut asked).into_iter().peekable();
        let step = self.scheduler.step_with_slots(
            now,
            |ask| {
                let answer = match told.next_if(|(before, _)| *before == ask) {
                    Some((_, answer)) => answer,
                    None => grant(ask),
                };
                asked.push((ask, answer));
                answer
            },
            slots,
        );
        if let Step::Idle(Some(end)) = step
            && !asked.is_empty()
            // Runs in flight have clocks of their own.
            && self.scheduler.flights.is_empty()
        {
            // A group that found no slot asks again then, and the plan does not
            // always say so. One refused now names this moment itself.
            let retries = self.scheduler.groups.values().filter_map(|g| g.slot_retry);
            let until = retries.filter(|&at| at > now).fold(end, u64::min);
            self.refused = Some(Refused { until, asked });
        }
        step
    }

    /// The pool refused the last question, and it still stands.
    pub fn is_refused(&self, now: u64) -> bool {
        self.refused.as_ref().is_some_and(|r| r.until > now)
    }

    /// How many plans were made. Diagnostic only.
    pub fn plans(&self) -> u64 {
        self.plans
    }

    /// Asked before each plan, and mostly nothing has moved.
    pub fn refresh_routes(&mut self, route: impl FnMut(&Work) -> (Placement, Placement)) {
        if self.scheduler.refresh_routes(route) {
            self.refused = None;
        }
    }

    /// Only forgets waits that are over.
    pub fn peer_wait(&mut self, now: u64) -> Option<(usize, String)> {
        self.scheduler.peer_wait(now)
    }
}

impl Deref for Planner {
    type Target = Scheduler;
    fn deref(&self) -> &Scheduler {
        &self.scheduler
    }
}

impl DerefMut for Planner {
    fn deref_mut(&mut self) -> &mut Scheduler {
        self.refused = None;
        &mut self.scheduler
    }
}
