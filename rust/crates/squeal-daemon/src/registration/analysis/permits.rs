//! Lint's permits through the registration's own `Analysis` handle (032-381,
//! bridge `NOTES.md`). Clone refusals keep the 2 s recheck. A host demand
//! lives 250 ms, so an unanswered or refused one is offered again in memory
//! while the lane idles, never by a provider pass per poll and never by
//! claiming ahead of the pass: only the pass's backlog part claims.
use squeal_lint::{pass::LintGate, surface::LintWaitCause};
use squeal_scheduler::capacity::{Analysis, AnalysisPermit, AnalysisWait};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

/// One inline look while the host has not answered. No lock is held.
pub(super) const PENDING_STEP: Duration = Duration::from_millis(25);
/// Inline looks before the part loop yields to the next tool.
const PENDING_STEPS: u32 = 4;
/// Idle renewal, well inside the 250 ms demand interest.
pub(super) const RENEW: Duration = Duration::from_millis(100);

pub(super) struct Permits {
    analysis: Analysis,
    origin: Instant,
    /// Serializes every ask and renewal with the lane's supersession.
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// The lane's published generation. Only its passes may ask.
    current: u64,
    /// The generation whose pass ended waiting on the host, with the last
    /// answer it saw. Only that generation renews.
    waiting: Option<(u64, AnalysisWait)>,
}

/// What the idle lane should do after one renewal.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Renewal {
    /// Nothing to renew for this generation.
    Idle,
    /// Same answer: offer again after `RENEW`.
    Again,
    /// The answer moved (a stage, a refusal to record, clone accounting):
    /// run the pass now.
    Run,
}

/// Nothing to record: no answer yet, or a superseded pass.
fn pending(limit: usize) -> LintGate {
    LintGate {
        pending: true,
        busy: None,
        limit: limit as f64,
        cause: LintWaitCause::Queue,
    }
}

impl Permits {
    pub fn new(analysis: Analysis, origin: Instant) -> Self {
        Self {
            analysis,
            origin,
            state: Default::default(),
        }
    }
    fn now(&self) -> u64 {
        self.origin.elapsed().as_millis() as u64
    }

    /// Publishes the lane's next generation under the ask lock, so no ask
    /// of an older pass follows it, and ends the lint demand with its
    /// unclaimed stage. A part already running keeps its charge.
    pub fn invalidate(&self, publish: impl FnOnce() -> u64) {
        let mut state = self.state.lock().unwrap();
        state.current = publish();
        state.waiting = None;
        self.analysis.withdraw();
    }

    /// An edit part: executing on this root's mark, never a permit. A
    /// superseded pass starts no part.
    pub fn edit(&self, generation: u64) -> Result<AnalysisPermit, LintGate> {
        let state = self.state.lock().unwrap();
        if state.current != generation {
            return Err(pending(0));
        }
        Ok(self.analysis.running_edit())
    }

    /// A backlog part of the pass at `generation`. Waits inline only while
    /// the host has not answered, briefly, sleeping without a lock. A
    /// superseded pass never asks again.
    pub fn backlog(&self, generation: u64) -> Result<AnalysisPermit, LintGate> {
        for step in 0..=PENDING_STEPS {
            if step > 0 {
                std::thread::sleep(PENDING_STEP);
            }
            let mut state = self.state.lock().unwrap();
            if state.current != generation {
                return Err(pending(0));
            }
            let (limit, wait) = match self.analysis.try_lint(self.now()) {
                Ok(permit) => return Ok(permit),
                Err(refused) => refused,
            };
            let real = LintGate {
                pending: false,
                ..pending(limit)
            };
            match wait {
                AnalysisWait::Clone => {
                    // No clone room: end any demand of ours now.
                    state.waiting = None;
                    self.analysis.withdraw();
                    return Err(real);
                }
                AnalysisWait::Busy => {
                    state.wait(generation, wait);
                    return Err(real);
                }
                AnalysisWait::Pending | AnalysisWait::Ready if step == PENDING_STEPS => {
                    state.wait(generation, AnalysisWait::Pending);
                    return Err(pending(limit));
                }
                AnalysisWait::Pending | AnalysisWait::Ready => (),
            }
        }
        unreachable!("the last step returns")
    }

    /// A pass starts: only its own backlog parts may leave it waiting.
    pub fn begin(&self) {
        self.state.lock().unwrap().waiting = None;
    }

    /// The current pass at `generation` ended. Without a wait of its own,
    /// no lint demand may outlive it. A superseded one was ended already.
    pub fn end(&self, generation: u64) {
        let state = self.state.lock().unwrap();
        if state.current == generation && !state.mine(generation) {
            self.analysis.withdraw();
        }
    }

    /// The lane exited: no lint demand outlives it.
    pub fn cancel(&self) {
        let mut state = self.state.lock().unwrap();
        state.waiting = None;
        self.analysis.withdraw();
    }

    /// Whether the idle lane at `generation` renews a demand.
    pub fn renewing(&self, generation: u64) -> bool {
        let state = self.state.lock().unwrap();
        state.current == generation && state.mine(generation)
    }

    /// One idle renewal for `generation`. Never claims.
    pub fn renew(&self, generation: u64) -> Renewal {
        let mut state = self.state.lock().unwrap();
        let last = match state.waiting {
            Some((g, last)) if g == generation && state.current == generation => last,
            _ => return Renewal::Idle,
        };
        let now = self.analysis.offer(self.now());
        if now == last {
            return Renewal::Again;
        }
        if now == AnalysisWait::Clone {
            // No clone room: no demand of ours left to keep alive.
            state.waiting = None;
            self.analysis.withdraw();
        }
        Renewal::Run
    }
}

impl State {
    fn mine(&self, generation: u64) -> bool {
        self.waiting.is_some_and(|(g, _)| g == generation)
    }
    fn wait(&mut self, generation: u64, wait: AnalysisWait) {
        // A refusal to record outranks an unanswered ask of the same pass.
        if self.waiting != Some((generation, AnalysisWait::Busy)) {
            self.waiting = Some((generation, wait));
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/registration/permits.rs"]
pub(super) mod tests;
