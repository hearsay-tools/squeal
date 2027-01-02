use super::*;
use crate::{consumers::HandoffStamp, registration::Moves};
use receipts::{Pin, Poll, WaitKind};
use squeal_hooks::{MAX_POLL_MS, WaitId};

/// Only for stamped live Claude Wait. The generation stays in Prepare.
#[derive(Clone, Copy)]
pub(in crate::service::hooks) enum DirectIdle {
    Tentative { epoch: u64 },
    Confirmed,
}

pub(in crate::service) struct Entry {
    pub harness: Harness,
    prepare: Box<Prepare>,
    pub handed: bool,
    pub kept: bool,
    pub clock: Clock,
    deadline: Instant,
    clean_head: Option<Option<String>>,
    pub(in crate::service::hooks) direct_idle: Option<DirectIdle>,
    pub policy_digest: Option<[u8; 32]>,
}

pub(crate) struct Parked {
    entry: Entry,
    state: State,
}

impl Parked {
    pub(in crate::service::hooks) fn same_wait(&self, p: &Prepare) -> bool {
        let old = &self.entry.prepare;
        (old.started_ms, &old.event) == (p.started_ms, &p.event)
    }
}

/// Also cancels on token-generation failure inside claim/defer. After a
/// rotation or successful claim only the old token is named, so this is inert.
struct Checkout<'a> {
    book: &'a Book,
    pin: Pin,
    token: WaitId,
}
impl Drop for Checkout<'_> {
    fn drop(&mut self) {
        let _ = self.book.cancel(&self.pin, &self.token);
    }
}

type CheckedOut = Poll<super::super::Continuation>;

pub(in crate::service) struct Step<'a> {
    entry: Entry,
    pub(super) state: Option<State>,
    checkout: Option<Checkout<'a>>,
    poll: Option<CheckedOut>,
    won: bool,
}

impl<'a> Step<'a> {
    pub(in crate::service) fn take(ctx: &mut Live<'a>, hook: &Hook) -> Result<Self> {
        match &hook.action {
            Action::Prepare(p) | Action::PrepareHanded(p) | Action::PrepareKept(p) => {
                let anchor = Instant::now();
                #[cfg(test)]
                let anchor = crate::service::faults::peer_clock::instant().unwrap_or(anchor);
                let clock = Clock::new(p.started_ms, now()?, anchor)?;
                let deadline = clock.limit(hook.harness, &p.event).unwrap_or(ctx.deadline);
                Self::start(ctx, hook, p, clock, deadline)
            }
            Action::Poll(id) => {
                let p = pin(ctx)?;
                let mut poll = ctx.book.poll(p, id).map_err(refusal)?;
                let checkout = Checkout {
                    book: ctx.book,
                    pin: p.clone(),
                    token: id.clone(),
                };
                let mut parked = poll.state.take().ok_or(Refusal::Failed)?;
                parked.entry.deadline = parked.entry.deadline.min(poll.deadline());
                let mut step = Self::resume(ctx, parked)?;
                step.checkout = Some(checkout);
                step.poll = Some(poll);
                step.won = false;
                Ok(step)
            }
            _ => Err(Refusal::Invalid),
        }
    }

    fn start(
        ctx: &mut Live<'_>,
        hook: &Hook,
        prepare: &Prepare,
        clock: Clock,
        deadline: Instant,
    ) -> Result<Self> {
        let entry = Entry {
            harness: hook.harness,
            prepare: Box::new(prepare.clone()),
            handed: matches!(hook.action, Action::PrepareHanded(_)),
            kept: matches!(hook.action, Action::PrepareKept(_)),
            clock,
            deadline,
            clean_head: None,
            policy_digest: None,
            direct_idle: None,
        };
        Self::new(ctx, entry, None)
    }

    fn new(ctx: &mut Live<'_>, entry: Entry, state: Option<State>) -> Result<Self> {
        ctx.deadline = ctx.deadline.min(entry.deadline);
        ctx.recheck()?;
        Ok(Self {
            entry,
            state,
            checkout: None,
            poll: None,
            won: true,
        })
    }

    /// Use the table's original Prepare. Cancellation still belongs to the caller.
    pub(in crate::service) fn resume_unbound(
        ctx: &mut Live<'_>,
        hook: &Hook,
        clock: Clock,
        deadline: Instant,
    ) -> Result<Self> {
        let Action::Prepare(prepare) = &hook.action else {
            return Err(Refusal::Invalid);
        };
        Self::start(ctx, hook, prepare, clock, deadline)
    }

    pub(super) fn park_first(self, state: FastState) -> Parked {
        Parked {
            entry: self.entry,
            state: State::Fast(state),
        }
    }

    pub(super) fn resume(ctx: &mut Live<'_>, parked: Parked) -> Result<Self> {
        Self::new(ctx, parked.entry, Some(parked.state))
    }

    pub(in crate::service) fn entry(&self) -> &Entry {
        &self.entry
    }
    pub(in crate::service::hooks) fn set_direct_idle(&mut self, state: DirectIdle) {
        self.entry.direct_idle = Some(state);
    }
    /// Nothing is owed: the turn goes on, or has ended that way (`idle`).
    pub(super) fn empty_idle(&mut self, idle: bool) {
        if matches!(self.entry.direct_idle, Some(DirectIdle::Confirmed))
            && let Some(poll) = &mut self.poll
        {
            poll.empty_idle = true;
            poll.idle = idle;
        }
    }
    /// As for `empty_idle`, but with files owed: the engine had nothing under
    /// way, and `moves` was read before the look that found no news.
    pub(super) fn still_idle(&mut self, moves: Moves) {
        if matches!(self.entry.direct_idle, Some(DirectIdle::Confirmed))
            && let Some(poll) = &mut self.poll
        {
            poll.still = Some(moves);
            poll.idle = true;
        }
    }
    pub(in crate::service) fn bind_policy(&mut self, digest: [u8; 32]) {
        self.entry.policy_digest = Some(digest);
    }
    pub(in crate::service) fn prepare(&self) -> &Prepare {
        &self.entry.prepare
    }
    pub(in crate::service) fn take_fast(&mut self) -> Result<Option<FastState>> {
        match self.state.take() {
            None => Ok(None),
            Some(State::Fast(state)) => Ok(Some(state)),
            Some(_) => Err(Refusal::Conflict),
        }
    }
    pub(super) fn take_slow(&mut self) -> Result<Option<(stop::Slow, Option<HandoffStamp>)>> {
        match self.state.take() {
            None => Ok(None),
            Some(State::Slow(slow)) if slow.accepted_handoff().is_none() => Ok(Some((slow, None))),
            Some(State::AcceptedSlow(slow, stamp)) => Ok(Some((slow, Some(stamp)))),
            Some(_) => Err(Refusal::Conflict),
        }
    }
    pub(in crate::service) fn state_mut(&mut self) -> Option<&mut State> {
        self.state.as_mut()
    }
    pub(in crate::service) fn clean_head(&self) -> Option<Option<&str>> {
        self.entry.clean_head.as_ref().map(|head| head.as_deref())
    }
    pub(in crate::service) fn cache_head(&mut self, head: Option<String>) -> Result<()> {
        if self.entry.clean_head.is_some() {
            return Err(Refusal::Conflict);
        }
        if head.as_ref().is_some_and(|s| s.capacity() > 128) {
            return Err(Refusal::TooLarge);
        }
        self.entry.clean_head = Some(head);
        Ok(())
    }

    fn recheck(&self, ctx: &Live<'_>) -> Result<()> {
        ctx.recheck()?;
        if let Some(old) = &self.checkout {
            if !std::ptr::eq(old.book, ctx.book) || pin(ctx)?.identity() != old.pin.identity() {
                return Err(Refusal::Conflict);
            }
            old.book.current(&old.pin).map_err(refusal)?;
        }
        Ok(())
    }

    /// Win cancellation before intermediate actions such as group dispatch
    /// or trimming. Re-parking keeps the same machine and absolute deadline.
    pub(in crate::service) fn win(&mut self, ctx: &Live<'_>) -> Result<()> {
        self.recheck(ctx)?;
        if !self.won {
            ctx.book
                .finish(self.poll.take().ok_or(Refusal::Conflict)?)
                .map_err(refusal)?;
            self.won = true;
        }
        Ok(())
    }
    pub(in crate::service) fn finish(mut self, ctx: &Live<'_>) -> Result<()> {
        self.win(ctx)
    }

    pub(in crate::service) fn claim<'b>(&mut self, ctx: &Live<'b>) -> Result<Lease<'b>> {
        self.recheck(ctx)?;
        // The extra Claude timeout interval is for TouchSeen, never news.
        let mut by = report_by(ctx);
        if let Some(news_by) = self.news_by() {
            by = by.min(news_by);
        }
        let lease = if self.won {
            ctx.book.reserve(pin(ctx)?, by)
        } else {
            ctx.book
                .claim(self.poll.take().ok_or(Refusal::Conflict)?, by)
        }
        .map_err(refusal)?;
        self.won = true;
        Ok(Lease::new(ctx.book, lease))
    }

    fn news_by(&self) -> Option<Instant> {
        let Event::Wait { timeout_ms } = self.prepare().event else {
            return None;
        };
        let clock = self.entry.clock;
        Some(clock.by(clock.started() + u64::from(timeout_ms)))
    }

    pub(in crate::service) fn pending(
        mut self,
        ctx: &Live<'_>,
        state: State,
        retry_ms: u32,
    ) -> Result<Reply> {
        if self.state.is_some() {
            return Err(Refusal::Conflict);
        }
        self.state = Some(state);
        self.defer(ctx, retry_ms)
    }

    pub(in crate::service) fn defer(self, ctx: &Live<'_>, retry_ms: u32) -> Result<Reply> {
        if !(1..=MAX_POLL_MS).contains(&retry_ms) {
            return Err(Refusal::Invalid);
        }
        self.recheck(ctx)?;
        let p = pin(ctx)?;
        let deadline = self.entry.deadline;
        let news_by = self.news_by().filter(|_| self.entry.direct_idle.is_some());
        let retry_ms = if news_by.is_some() {
            retry_ms.min(parked_delay(news_by))
        } else {
            retry_ms
        };
        let parked = Parked {
            entry: self.entry,
            state: self.state.ok_or(Refusal::Invalid)?,
        };
        let kind = parked.state.kind(&parked.entry.prepare.event)?;
        let wait = if self.won {
            if let Some(by) = news_by {
                ctx.book.wait_stamped_idle(p, deadline, by, Some(parked))
            } else if kind == WaitKind::Slow
                || (kind == WaitKind::Idle && parked.entry.harness == Harness::ClaudeCode)
            {
                ctx.book.wait_until(p, kind, deadline, Some(parked))
            } else {
                ctx.book.wait(p, kind, deadline, Some(parked))
            }
        } else {
            let mut poll = self.poll.ok_or(Refusal::Conflict)?;
            poll.state = Some(parked);
            ctx.book.defer(poll)
        }
        .map_err(refusal)?;
        Ok(Reply::Pending { wait, retry_ms })
    }
}
