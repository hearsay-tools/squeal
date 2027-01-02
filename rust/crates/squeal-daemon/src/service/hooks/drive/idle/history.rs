//! The caller, not an engine book, owns the waiter lock and original clock.
use super::*;
use crate::service::hooks::peer_idle;
use std::ops::ControlFlow::{self, Break, Continue};

impl<'a> Live<'a> {
    pub(in crate::service) fn resume_idle(&mut self, step: Step<'a>) -> Result<Reply> {
        self.engine()?;
        let Event::Wait { timeout_ms } = step.prepare().event else {
            return Err(Refusal::Invalid);
        };
        wait(self, step, timeout_ms)
    }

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
        if !matches!(hook.action, Action::Prepare(_)) {
            return Err(Refusal::Invalid);
        }
        let step = Step::take(self, hook)?;
        self.history_idle_step(hook, step, news_by, |_| {
            win().then_some(()).ok_or(Refusal::Conflict)
        })
    }

    pub(in crate::service) fn history_idle_step(
        &mut self,
        hook: &Hook,
        mut step: Step<'a>,
        news_by: Instant,
        win: impl FnOnce(&Self) -> Result<()>,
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
        let clock = step.entry().clock;
        let news_by = news_by.min(clock.by(clock.started() + u64::from(timeout_ms)));
        self.deadline = self.deadline.min(news_by + Duration::from_secs(2));
        self.recheck()?;
        let win = |ctx: &Self| {
            win(ctx)?;
            check_policy(ctx, &step)
        };
        if Instant::now() >= news_by {
            win(self)?;
            return timeout(self, step).map(Break);
        }
        self.deadline = self.deadline.min(news_by);
        let delay = |ctx: &Live<'_>, ms: u32| {
            ctx.recheck()?;
            let remaining = news_by
                .checked_duration_since(Instant::now())
                .ok_or(Refusal::Unavailable)?;
            Ok(Continue(Duration::from_millis(ms.into()).min(remaining)))
        };
        let mut machine = IdleWait::new(clock.started(), timeout_ms, Some(turn));
        if scope(self)? != Some(true) {
            let IdleAction::Pending { wait, .. } = empty(&mut machine, clock, turn) else {
                return Err(Refusal::Conflict);
            };
            return delay(self, wait.retry_ms);
        }
        let mode = Mode::History(self.env);
        let mut observed = probe(self, &step, timeout_ms, mode)?;
        let mut lease = None;
        if matches!(observed.action, IdleAction::Wake(_)) {
            win(self)?;
            let claim = step.claim(self)?;
            let (confirmed, prepared) =
                wake::read(self, prepare, false, clock, &mut machine, mode)?;
            check_read(&step, &confirmed)?;
            if matches!(confirmed.action, IdleAction::Wake(_)) {
                return wake::wake(self, claim, hook.harness, prepared).map(Break);
            }
            // Unlike a busy live engine, this owner has no pending lanes to
            // consult later. Commit a witnessed rekey now, even if K returns
            // before the next observation. Never trim from the earlier probe.
            observed = confirmed;
            lease = Some(claim);
        } else if matches!(observed.action, IdleAction::Pending { trim: Some(_), .. }) {
            win(self)?;
        }
        let IdleAction::Pending { wait, trim: change } = observed.action else {
            return Err(Refusal::Conflict);
        };
        if let Some(next) = change {
            trim(
                self,
                lease,
                observed.prior.ok_or(Refusal::Conflict)?,
                next,
                observed.guard,
            )?;
        }
        delay(self, wait.retry_ms)
    }
}

// Only a Claude Wait continued from unbound observation has a pinned digest.
// Compare quiet steps too, and the actual projection after a claim.
pub(super) fn check_policy(ctx: &Live<'_>, step: &Step<'_>) -> Result<()> {
    if let Some(expected) = step.entry().policy_digest
        && expected != peer_idle::policy(ctx)?
    {
        return Err(Refusal::Conflict);
    }
    Ok(())
}

pub(super) fn check_read(step: &Step<'_>, read: &Observation) -> Result<()> {
    if let Some(expected) = step.entry().policy_digest
        && expected != peer_idle::digest(read.guard.external().policy())
    {
        return Err(Refusal::Conflict);
    }
    Ok(())
}
