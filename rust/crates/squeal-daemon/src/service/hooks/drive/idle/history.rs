//! The caller, not an engine book, owns the waiter lock and original clock.
use super::*;
use std::ops::ControlFlow::{self, Break, Continue};

impl Live<'_> {
    /// One unbound observation under HistoryAccess or Private::with_call.
    /// Pass the admitted Prepare, original monotonic news cutoff (excluding
    /// Claude's final 2 s), and a nonblocking race against cancellation. Win
    /// before the first effect or reservation. Never retain this Call on a
    /// delay: close private ownership and re-admit with the original g/turn.
    /// Only a terminal Wake needs a vote, on this exact owner (suspend the
    /// private book before output). Never replay a refused or lost operation.
    pub fn history_idle(
        &mut self,
        hook: &Hook,
        news_by: Instant,
        win: impl FnOnce() -> bool,
    ) -> Result<ControlFlow<Reply, Duration>> {
        self.history_presence()?;
        let Action::Prepare(prepare) = &hook.action else {
            return Err(Refusal::Invalid);
        };
        let Event::Wait { timeout_ms } = prepare.event else {
            return Err(Refusal::Invalid);
        };
        let who = pin(self)?.identity();
        if hook.harness != Harness::ClaudeCode
            || who.harness != hook.harness
            || hook.agent != who.agent
            || hook.session != who.session
            || prepare
                .generation
                .as_ref()
                .is_some_and(|g| g != &who.action)
        {
            return Err(Refusal::Conflict);
        }
        let turn = pin(self)?.turn();
        let mut step = Step::take(self, hook)?;
        let clock = step.clock();
        let news_by = news_by.min(clock.by(clock.started() + u64::from(timeout_ms)));
        self.deadline = self.deadline.min(news_by + Duration::from_secs(2));
        self.recheck()?;
        let win = || {
            if win() {
                Ok(())
            } else {
                Err(Refusal::Conflict)
            }
        };
        if Instant::now() >= news_by {
            win()?;
            return timeout(self, step).map(Break);
        }
        self.deadline = self.deadline.min(news_by);
        let delay = |ctx: &Live<'_>, ms: u32| {
            ctx.recheck()?;
            Ok(Continue(
                Duration::from_millis(ms.into())
                    .min(news_by.saturating_duration_since(Instant::now())),
            ))
        };
        if !has_scope(self)? {
            return delay(self, 250);
        }
        let mode = Mode::History(self.env);
        let (action, prior, guard) = probe(self, &step, timeout_ms, mode)?;
        match action {
            IdleAction::Pending { wait, trim: change } => {
                if let Some(next) = change {
                    win()?;
                    trim(self, prior.ok_or(Refusal::Conflict)?, next, guard)?;
                }
                delay(self, wait.retry_ms)
            }
            IdleAction::Wake(_) => {
                win()?;
                let lease = step.claim(self)?;
                let mut machine = IdleWait::new(clock.started(), timeout_ms, Some(turn));
                let (action, delta) = wake::read(self, prepare, false, clock, &mut machine, mode)?;
                match action {
                    IdleAction::Wake(_) => {
                        wake::wake(self, lease, hook.harness, delta.prepared).map(Break)
                    }
                    IdleAction::Pending { wait, .. } => {
                        lease.abandon();
                        delay(self, wait.retry_ms)
                    }
                    _ => Err(Refusal::Conflict),
                }
            }
            _ => Err(Refusal::Conflict),
        }
    }
}
