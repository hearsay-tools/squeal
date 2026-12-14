#[path = "idle/clock.rs"]
mod idle_clock;
pub(in crate::service) use super::slow::history::*;
use super::*;
use crate::consumers::HandoffStamp;
use receipts::{Pin, Poll, WaitKind};
use squeal_hooks::{MAX_POLL_MS, WaitId};

#[derive(Clone, Copy)]
pub(in crate::service) struct Clock {
    started: u64,
    epoch: u64,
    anchor: Instant,
}

impl Clock {
    pub(in crate::service) fn slow(hook: &Hook) -> Result<Self> {
        let p = prepare_slow(hook)?;
        let anchor = Instant::now();
        let clock = Self::new(p.started_ms, now()?, anchor)?;
        if clock.slow_deadline() <= anchor {
            return Err(Refusal::Unavailable);
        }
        Ok(clock)
    }
    pub(in crate::service) fn slow_deadline(self) -> Instant {
        self.by(self.started.saturating_add(3_600_000))
    }
    fn new(started: i64, epoch: i64, anchor: Instant) -> Result<Self> {
        let started = u64::try_from(started).map_err(|_| Refusal::Invalid)?;
        let epoch = u64::try_from(epoch).map_err(|_| Refusal::Failed)?;
        Ok(Self {
            started: started.min(epoch),
            epoch,
            anchor,
        })
    }
    pub(in crate::service) fn started(self) -> u64 {
        self.started
    }
    pub(in crate::service) fn now(self) -> u64 {
        self.epoch
            .saturating_add(self.anchor.elapsed().as_millis() as u64)
    }
    pub(in crate::service) fn by(self, epoch_ms: u64) -> Instant {
        self.anchor + Duration::from_millis(epoch_ms.saturating_sub(self.epoch).min(3_600_000))
    }
    fn limit(self, harness: Harness, event: &Event) -> Option<Instant> {
        let ms = match event {
            Event::Stop { guarded: false, .. } | Event::SubagentStop { .. } | Event::Settle => {
                2_000
            }
            Event::StopSlow { .. } => return Some(self.slow_deadline()),
            // Claude alone has a final timeout touch outside the news window.
            Event::Wait { timeout_ms } => {
                u64::from(*timeout_ms)
                    + if harness == Harness::ClaudeCode {
                        2000
                    } else {
                        0
                    }
            }
            _ => return None,
        };
        Some(self.by(self.started.saturating_add(ms)))
    }
}

/// Retain the original absence across first Stop grace, never a delivery
/// plan, engine projection or reservation.
pub(in crate::service) struct FastState {
    pub machine: stop::Fast,
    pub leaving_at: Option<crate::consumers::LeaveStamp>,
    pub absence: Option<crate::consumers::Absence>,
}

pub(in crate::service) enum State {
    Fast(FastState),
    Slow(stop::Slow),
    AcceptedSlow(stop::Slow, HandoffStamp),
    Idle(stop::IdleWait),
}

impl State {
    /// Pair an unfinished policy with the actual stamp from its first
    /// accepted observation.
    pub(in crate::service) fn slow(
        machine: stop::Slow,
        stamp: Option<HandoffStamp>,
    ) -> Result<Self> {
        if machine.accepted_handoff() != stamp.map(|s| s.at() as u64) {
            return Err(Refusal::Conflict);
        }
        Ok(match stamp {
            Some(s) => Self::AcceptedSlow(machine, s),
            None => Self::Slow(machine),
        })
    }
}

struct Entry {
    harness: Harness,
    prepare: Box<Prepare>,
    handed: bool,
    kept: bool,
    clock: Clock,
    deadline: Instant,
    clean_head: Option<Option<String>>,
    policy_digest: Option<[u8; 32]>,
}

pub(crate) struct Parked {
    entry: Entry,
    state: State,
}

impl Parked {
    fn kind(&self) -> Result<WaitKind> {
        match (&self.entry.prepare.event, &self.state) {
            (
                Event::Stop { guarded: false, .. } | Event::SubagentStop { .. } | Event::Settle,
                State::Fast(_),
            ) => Ok(WaitKind::Fast),
            (
                Event::StopSlow { guarded: false },
                State::Slow(slow) | State::AcceptedSlow(slow, _),
            ) => {
                if !slow.fits(stop::MAX_ASKED_NAMES, stop::MAX_ASKED_BYTES) {
                    return Err(Refusal::TooLarge);
                }
                Ok(WaitKind::Slow)
            }
            (Event::Wait { .. }, State::Idle(_)) => Ok(WaitKind::Idle),
            _ => Err(Refusal::Invalid),
        }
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
    state: Option<State>,
    checkout: Option<Checkout<'a>>,
    poll: Option<CheckedOut>,
    won: bool,
}

impl<'a> Step<'a> {
    pub(in crate::service) fn take(ctx: &mut Live<'a>, hook: &Hook) -> Result<Self> {
        let step = match &hook.action {
            Action::Prepare(p) | Action::PrepareHanded(p) | Action::PrepareKept(p) => {
                let anchor = Instant::now();
                let clock = Clock::new(p.started_ms, now()?, anchor)?;
                let deadline = clock.limit(hook.harness, &p.event).unwrap_or(ctx.deadline);
                Self {
                    entry: Entry {
                        harness: hook.harness,
                        prepare: p.clone(),
                        handed: matches!(hook.action, Action::PrepareHanded(_)),
                        kept: matches!(hook.action, Action::PrepareKept(_)),
                        clock,
                        deadline,
                        clean_head: None,
                        policy_digest: None,
                    },
                    state: None,
                    checkout: None,
                    poll: None,
                    won: true,
                }
            }
            Action::Poll(id) => {
                let p = pin(ctx)?;
                let mut poll = ctx.book.poll(p, id).map_err(refusal)?;
                let checkout = Checkout {
                    book: ctx.book,
                    pin: p.clone(),
                    token: id.clone(),
                };
                let Parked { mut entry, state } = poll.state.take().ok_or(Refusal::Failed)?;
                entry.deadline = entry.deadline.min(poll.deadline());
                Self {
                    entry,
                    state: Some(state),
                    checkout: Some(checkout),
                    poll: Some(poll),
                    won: false,
                }
            }
            _ => return Err(Refusal::Invalid),
        };
        ctx.deadline = ctx.deadline.min(step.entry.deadline);
        ctx.recheck()?;
        Ok(step)
    }

    /// Rebuild from the table's original Prepare, not the Poll. No receipt
    /// checkout here: cancellation still belongs to the unbound caller.
    pub(in crate::service) fn resume_unbound(
        ctx: &mut Live<'a>,
        hook: &Hook,
        clock: Clock,
        deadline: Instant,
    ) -> Result<Self> {
        let Action::Prepare(prepare) = &hook.action else {
            return Err(Refusal::Invalid);
        };
        ctx.deadline = ctx.deadline.min(deadline);
        ctx.recheck()?;
        Ok(Self {
            entry: Entry {
                harness: hook.harness,
                prepare: prepare.clone(),
                clock,
                deadline,
                clean_head: None,
                policy_digest: None,
                handed: false,
                kept: false,
            },
            state: None,
            checkout: None,
            poll: None,
            won: true,
        })
    }

    // First Stop parks before any receipt checkout. Its caller still has to
    // win the absent token before opening and adopting a real registration.
    pub(super) fn park_first(self, state: FastState) -> Parked {
        Parked {
            entry: self.entry,
            state: State::Fast(state),
        }
    }
    pub(super) fn resume_first(ctx: &mut Live<'_>, parked: Parked) -> Result<Self> {
        ctx.deadline = ctx.deadline.min(parked.entry.deadline);
        ctx.recheck()?;
        Ok(Self {
            entry: parked.entry,
            state: Some(parked.state),
            checkout: None,
            poll: None,
            won: true,
        })
    }

    pub(super) fn resume_slow(
        ctx: &mut Live<'_>,
        hook: &Hook,
        seed: SlowSeed,
        head: Option<Option<String>>,
        accepted: Option<HandoffStamp>,
    ) -> Result<Self> {
        let Action::Prepare(prepare) = &hook.action else {
            return Err(Refusal::Invalid);
        };
        let mut step = Self::resume_first(
            ctx,
            Parked {
                entry: Entry {
                    harness: hook.harness,
                    prepare: prepare.clone(),
                    clock: seed.clock,
                    deadline: seed.deadline,
                    policy_digest: Some(seed.policy),
                    clean_head: None,
                    handed: false,
                    kept: false,
                },
                state: State::slow(seed.machine, accepted)?,
            },
        )?;
        if let Some(head) = head {
            step.cache_head(head)?;
        }
        Ok(step)
    }
    pub(in crate::service) fn bind_policy(&mut self, digest: [u8; 32]) {
        self.entry.policy_digest = Some(digest);
    }
    pub(super) fn policy_digest(&self) -> Option<[u8; 32]> {
        self.entry.policy_digest
    }
    pub(in crate::service) fn harness(&self) -> Harness {
        self.entry.harness
    }
    pub(in crate::service) fn prepare(&self) -> &Prepare {
        &self.entry.prepare
    }
    pub(in crate::service) fn handed(&self) -> bool {
        self.entry.handed
    }
    pub(in crate::service) fn kept(&self) -> bool {
        self.entry.kept
    }
    pub(in crate::service) fn clock(&self) -> Clock {
        self.entry.clock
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
        if let Event::Wait { timeout_ms } = self.prepare().event {
            let clock = self.clock();
            by = by.min(clock.by(clock.started() + u64::from(timeout_ms)));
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
        let parked = Parked {
            entry: self.entry,
            state: self.state.ok_or(Refusal::Invalid)?,
        };
        let kind = parked.kind()?;
        let wait = if self.won {
            if kind == WaitKind::Slow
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

#[test]
fn clock_charges_setup_and_never_uses_a_future_entry_as_credit() {
    let at = Instant::now();
    let fast = Event::Stop {
        active: false,
        guarded: false,
    };
    let wait = Event::Wait {
        timeout_ms: squeal_hooks::MAX_WAIT_MS,
    };
    let by = |ms| Some(at + Duration::from_millis(ms));
    let delayed = Clock::new(1000, 2500, at).unwrap();
    assert_eq!(delayed.limit(Harness::ClaudeCode, &fast), by(500));
    assert_eq!(delayed.limit(Harness::Pi, &wait), by(3_538_500));
    assert_eq!(delayed.limit(Harness::ClaudeCode, &wait), by(3_540_500));
    let future = Clock::new(3000, 2500, at).unwrap();
    assert_eq!(future.started(), 2500);
    assert_eq!(future.limit(Harness::Codex, &fast), by(2000));
    assert_eq!(
        future.limit(Harness::Codex, &Event::StopSlow { guarded: false }),
        by(3_600_000)
    );
}
