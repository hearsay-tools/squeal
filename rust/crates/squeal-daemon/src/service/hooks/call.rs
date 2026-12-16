//! One event under the original admission. A historical observation is never
//! a live handle, even while a peer engine is ready on this clone.
//!
//! 032-160 join, `daemon-allocator` only:
//! - `Service::event` supplies the original engine. Use `engine()?` for the
//!   pinned handle, `recheck()?` after waits and projection. Never fall back
//!   from a failed engine operation to a historical decision.
//! - `HistoryAccess::admit` supplies a peer epoch. Obtain `history.call()?`
//!   for the driver. Encode against `history.epoch()` inside the callback.
//! - `Private::<Continuation>::with_call` supplies this same type but no
//!   peer, token route or engine. Keep the exact private owner for 142.
//! - On either history path use the childless `env`, endpoint false, and
//!   `history_presence()?` for the original decision, registration seed or
//!   an independent edit read with a confirmed ensure outcome. `presence()`
//!   alone is for a skipped ensure. Neither registration nor a recent beat
//!   is proof of validation. No Git, nudge, group request or Fresh here.
//! - For dependent immediate work carry `main_guard()?` into the actual
//!   writer closure and require `guard.revalidate(tx)?` alongside the turn
//!   and decision guards. Recheck outside SQL before submission. A refusal
//!   after a write does not prove rollback. Never replay a lost reply.
use super::*;

pub struct Call<'a> {
    pub scratch: &'a Scratch,
    pub settings: &'a Settings,
    pub(super) history: Option<hook_presence::History<'a>>,
    pub env: &'a WorktreeEnv,
    pub owner: &'a Owner,
    pub(crate) fence: EventFence<'a>,
    pub(crate) book: &'a Book,
    pub key: Key,
    pub pins: Option<Pins>,
    pub deadline: Instant,
}
impl<'a> Call<'a> {
    pub(super) fn engine_fence(&self) -> Result<&LiveFence<'a>> {
        match &self.fence {
            EventFence::Service(f) if f.engine.is_some() => Ok(f),
            _ => Err(Refusal::Unavailable),
        }
    }
    pub(super) fn engine_source(&self) -> Result<&'a Engine> {
        self.engine_fence()?.engine.ok_or(Refusal::Unavailable)
    }
    pub fn engine(&self) -> Result<&'a Handle> {
        Ok(&self.engine_source()?.handle)
    }
    /// Only after a committed End. Test-lane pending flags do not include
    /// lint waiting for an idle consumer. The timer survives a missed nudge.
    pub(super) fn nudge_lint(&self) -> Result<()> {
        if self.history.is_none() {
            let handle = self.engine()?;
            if handle.last().is_ok_and(|o| o.analysis[1].wake_at.is_some())
                && handle.nudge_pending(self.deadline).is_err()
            {
                self.recheck()?;
            }
        }
        Ok(())
    }
    /// No implicit ensure or edit warning. The owner must provide a confirmed
    /// outcome to History::after when an action depends on it.
    pub fn presence(&self) -> Result<Presence> {
        let Some(history) = &self.history else {
            self.recheck()?;
            return self
                .engine_source()?
                .presence(self.engine_fence()?.service, now()?);
        };
        self.fence.check(self.deadline)?;
        let presence = history
            .after(now()?, hook_presence::Ensure::Skipped, false)
            .map_err(unavailable)?;
        // History::after already reread the presence evidence. Check the
        // authority and exact turn after that read, not another projection.
        self.check_pin()?;
        Ok(presence)
    }
    pub fn history_presence(&self) -> Result<&hook_presence::History<'a>> {
        self.recheck()?;
        self.history.as_ref().ok_or(Refusal::Unavailable)
    }
    /// Move this guard into the dependent Main job alongside its other
    /// preconditions. It cannot replace the owner check outside SQL.
    pub fn main_guard(&self) -> Result<hook_presence::MainGuard> {
        self.history_presence()?.main_guard().map_err(unavailable)
    }
    pub fn recheck(&self) -> Result<()> {
        if let Some(history) = &self.history {
            self.fence.check(self.deadline)?;
            history.recheck(now()?).map_err(unavailable)?;
        }
        self.check_pin()
    }
    fn check_pin(&self) -> Result<()> {
        self.fence.check(self.deadline)?;
        if let Some((c, p)) = &self.pins {
            if c.key() != &self.key || p.identity().action != *c.generation() {
                return Err(Refusal::Conflict);
            }
            if self.history.is_some() {
                self.book.quiescent(p).map_err(refusal)?;
            } else {
                self.book.current(p).map_err(refusal)?;
            }
        } else {
            self.fence.check_absent()?;
        }
        Ok(())
    }
    /// Update the lifecycle CAS too, not only the caller's turn counter.
    pub fn advance(&mut self, p: receipts::Pin) -> Result<()> {
        let (_, turn) = self.pins.as_mut().ok_or(Refusal::Conflict)?;
        if turn.identity() != p.identity() {
            return Err(Refusal::Conflict);
        }
        *turn = p.clone();
        self.fence.expect_pin(p);
        self.recheck()
    }
    pub fn adopt(&mut self, c: consumers::Pin) -> Result<()> {
        let (bound, p) = self.fence.take_bound().ok_or(Refusal::Conflict)?;
        if bound != c || c.key() != &self.key {
            return Err(Refusal::Conflict);
        }
        self.fence.expect_pin(p.clone());
        self.pins = Some((c, p));
        self.recheck()
    }
    pub fn end_child(&mut self) -> Result<()> {
        self.recheck()?;
        let (c, p) = self.pins.as_ref().ok_or(Refusal::Conflict)?;
        self.owner.end_child(
            &self.settings.root,
            c,
            p.identity().harness,
            now()?,
            &mut self.fence,
            self.deadline,
        )?;
        self.pins = None;
        self.recheck()
    }
}
