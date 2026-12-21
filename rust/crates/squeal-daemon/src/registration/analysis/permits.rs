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
    /// The lane generation whose pass ended waiting on the host, with the
    /// last answer it saw. Only that generation renews.
    waiting: Mutex<Option<(u64, AnalysisWait)>>,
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

impl Permits {
    pub fn new(analysis: Analysis, origin: Instant) -> Self {
        Self {
            analysis,
            origin,
            waiting: Mutex::new(None),
        }
    }
    fn now(&self) -> u64 {
        self.origin.elapsed().as_millis() as u64
    }

    /// An edit part: executing on this root's mark, never a permit.
    pub fn edit(&self) -> AnalysisPermit {
        self.analysis.running_edit()
    }

    /// A backlog part of the pass at `generation`. Waits inline only while
    /// the host has not answered, briefly; `stale` ends the wait at once.
    pub fn backlog(
        &self,
        generation: u64,
        stale: impl Fn() -> bool,
    ) -> Result<AnalysisPermit, LintGate> {
        for step in 0.. {
            let (limit, wait) = match self.analysis.try_lint(self.now()) {
                Ok(permit) => return Ok(permit),
                Err(refused) => refused,
            };
            let gate = |pending| LintGate {
                pending,
                busy: None,
                limit: limit as f64,
                cause: LintWaitCause::Queue,
            };
            match wait {
                AnalysisWait::Clone => return Err(gate(false)),
                AnalysisWait::Busy => {
                    self.wait(generation, wait);
                    return Err(gate(false));
                }
                AnalysisWait::Pending | AnalysisWait::Ready => {
                    if step == PENDING_STEPS || stale() {
                        self.wait(generation, AnalysisWait::Pending);
                        return Err(gate(true));
                    }
                    std::thread::sleep(PENDING_STEP);
                }
            }
        }
        unreachable!()
    }
    fn wait(&self, generation: u64, wait: AnalysisWait) {
        let mut waiting = self.waiting.lock().unwrap();
        // A refusal to record outranks an unanswered ask of the same pass.
        if waiting.is_none_or(|(g, w)| g != generation || w != AnalysisWait::Busy) {
            *waiting = Some((generation, wait));
        }
    }

    /// A pass starts: only its own backlog parts may leave it waiting.
    pub fn begin(&self) {
        *self.waiting.lock().unwrap() = None;
    }

    /// A pass at `generation` ended. Without a wait of its own, no lint
    /// demand may outlive it.
    pub fn end(&self, generation: u64) {
        let mine = self
            .waiting
            .lock()
            .unwrap()
            .is_some_and(|(g, _)| g == generation);
        if !mine {
            self.cancel();
        }
    }

    /// Hold, withdrawal, supersession without a pass, stop or retirement.
    pub fn cancel(&self) {
        *self.waiting.lock().unwrap() = None;
        self.analysis.withdraw();
    }

    /// Whether the idle lane at `generation` renews a demand.
    pub fn renewing(&self, generation: u64) -> bool {
        self.waiting
            .lock()
            .unwrap()
            .is_some_and(|(g, _)| g == generation)
    }

    /// One idle renewal for `generation`. Never claims.
    pub fn renew(&self, generation: u64) -> Renewal {
        let mut waiting = self.waiting.lock().unwrap();
        let Some((g, last)) = *waiting else {
            return Renewal::Idle;
        };
        if g != generation {
            return Renewal::Idle;
        }
        let now = self.analysis.offer(self.now());
        if now == last {
            return Renewal::Again;
        }
        // Clone accounting: no demand of ours left to keep alive.
        if now == AnalysisWait::Clone {
            *waiting = None;
        }
        Renewal::Run
    }
}

#[cfg(test)]
#[path = "../../../tests/registration/permits.rs"]
mod tests;
