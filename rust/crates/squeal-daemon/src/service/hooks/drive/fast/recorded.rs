//! 032-1059: the end of a turn beside an engine that does not answer in time.
//! It ended without a word of a failure that was recorded all the time, and the
//! agent left. Now it tells what is recorded, as a tool hook does (032-1044),
//! and says that the workspace is not confirmed.
use super::*;

/// As for the news of a tool hook, which reads the same.
const AFTER_CUT: Duration = Duration::from_millis(500);

/// Whether a recorded failure may be untold that no read has reached.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Owes {
    Nothing,
    /// None that counts at the last look. One can come after it.
    Unseen,
    Untold,
}
impl Owes {
    pub(super) fn saw(&mut self, untold: bool) {
        if *self != Self::Nothing {
            *self = if untold { Self::Untold } else { Self::Unseen };
        }
    }
}

impl Driver<'_> {
    /// Not for a child, and not for a quiet Stop, which tells no news.
    pub(super) fn may_owe(&mut self) {
        let child = matches!(self.step.prepare().event, Event::SubagentStop { .. });
        if self.phase == Phase::Precheck && !child {
            self.owes = Owes::Untold;
        }
    }

    /// Beside a runner that cannot list its files the engine proves nothing: its
    /// inventory lacks them. The Stop then decides on what is recorded, as a
    /// session start tells it, instead of ending in "hook unavailable".
    pub(super) fn unlisted(
        &self,
        ctx: &Live<'_>,
        owner: &hook_read::Owner<'_>,
    ) -> Result<Option<context::External>> {
        if !unlisted(ctx)? {
            return Ok(None);
        }
        let process = self.step.prepare().process.as_ref();
        let ext = owner.external(now()?, process, ctx.presence()?, ctx.deadline);
        ext.map(Some).map_err(unavailable)
    }

    /// The end of the live reads while a failure may be untold. After a first
    /// try, or for a poll that starts later, they have all the time.
    pub(super) fn cut(&self, ctx: &Live<'_>) -> Option<Instant> {
        let rest = match self.owes {
            Owes::Nothing => return None,
            Owes::Unseen => reread::ROOM,
            Owes::Untold => AFTER_CUT,
        };
        let cut = ctx.deadline.checked_sub(rest)?;
        (Instant::now() < cut).then_some(cut)
    }

    /// The recorded failures that no hook has told, or None and the Stop goes on
    /// as it would. It is news, not a decision: no reason to keep going, no
    /// hold, no end of the turn.
    pub(super) fn recorded(&mut self, ctx: &Live<'_>) -> Option<Reply> {
        // An engine that takes an edit in withdraws all keys first, and a
        // failure without one is not told. They can be back at the second cut.
        self.owes = match self.owes {
            Owes::Nothing => return None,
            Owes::Unseen => Owes::Nothing,
            Owes::Untold => Owes::Unseen,
        };
        let told = self.tell(ctx).ok().flatten();
        // A slow store can take this look past the second cut.
        if told.is_none() && self.owes == Owes::Unseen && self.cut(ctx).is_none() {
            return self.recorded(ctx);
        }
        told
    }

    pub(super) fn tell(&mut self, ctx: &Live<'_>) -> Result<Option<Reply>> {
        let lease = self.lease(ctx)?;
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
