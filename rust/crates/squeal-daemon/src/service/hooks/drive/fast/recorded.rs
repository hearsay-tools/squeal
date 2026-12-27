//! 032-1059: the end of a turn beside an engine that does not answer in time.
//! It ended without a word of a failure that was recorded all the time, and the
//! agent left. Now it tells what is recorded, as a tool hook does (032-1044),
//! and says that the workspace is not confirmed.
use super::*;

/// As `AFTER_CUT` of a tool hook, and the 0.2 s that a Stop may end after it.
const AFTER_CUT: Duration = Duration::from_millis(700);

impl Driver<'_> {
    /// Not for a child, and not for a quiet Stop, which tells no news.
    pub(super) fn may_owe(&mut self) {
        let child = matches!(self.step.prepare().event, Event::SubagentStop { .. });
        self.owes = self.phase == Phase::Precheck && !child;
    }

    /// The end of the live reads while a failure may be untold. After a first
    /// try, or for a poll that starts later, they have all the time.
    pub(super) fn cut(&self, ctx: &Live<'_>) -> Option<Instant> {
        let cut = ctx.deadline.checked_sub(AFTER_CUT)?;
        (self.owes && Instant::now() < cut).then_some(cut)
    }

    /// The recorded failures that no hook has told, or None and the Stop goes on
    /// as it would. It is news, not a decision: no reason to keep going, no
    /// hold, no end of the turn.
    pub(super) fn recorded(&mut self, ctx: &Live<'_>) -> Option<Reply> {
        if !std::mem::take(&mut self.owes) {
            return None;
        }
        self.tell(ctx).ok().flatten()
    }

    fn tell(&mut self, ctx: &Live<'_>) -> Result<Option<Reply>> {
        let lease = self.step.claim(ctx)?;
        let generation = consumer(ctx)?.generation().clone();
        let plan = Plan::Told(hook_read::News {
            event: context::Event::Stop,
            edited: false,
            at_revision: None,
            handed: self.step.entry().handed.then_some(&generation),
        });
        let (harness, prepare) = (self.step.entry().harness, self.step.prepare());
        let mode = Mode::Unanswered(ctx.env);
        let read = ctx.project(harness, prepare, mode, plan, |view, _| {
            view.settle_failures()
        })?;
        let Some((delta, _)) = read.filter(|(delta, _)| !delta.forget_rest) else {
            lease.abandon();
            return Ok(None);
        };
        self.pi = delta.prepared.pi;
        let speech = delta.prepared.text.map(|text| (text, false));
        match self.offer(ctx, lease, delta.prepared.bundle, speech)? {
            Next::Done(reply) => Ok(Some(reply)),
            _ => Err(Refusal::Failed),
        }
    }
}
