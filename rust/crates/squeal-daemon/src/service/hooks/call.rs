//! One event under the original admission. A historical observation is never
//! a live handle, even while a peer engine is ready on this clone.
use super::*;

pub struct Call<'a> {
    pub scratch: &'a Scratch,
    pub settings: &'a Settings,
    pub(super) history: Option<hook_presence::History<'a>>,
    pub env: &'a WorktreeEnv,
    pub owner: &'a Owner,
    pub(crate) fence: LiveFence<'a>,
    pub(crate) book: &'a Book,
    pub key: Key,
    pub pins: Option<Pins>,
    pub deadline: Instant,
}
impl<'a> Call<'a> {
    pub(super) fn engine_fence(&self) -> Result<&LiveFence<'a>> {
        self.engine_source()?;
        Ok(&self.fence)
    }
    pub(super) fn engine_source(&self) -> Result<&'a Engine> {
        self.fence.engine.ok_or(Refusal::Unavailable)
    }
    pub fn engine(&self) -> Result<&'a Handle> {
        Ok(&self.engine_source()?.handle)
    }
    /// No implicit ensure or edit warning. The owner must provide a confirmed
    /// outcome to History::after when an action depends on it.
    pub fn presence(&self) -> Result<Presence> {
        self.recheck()?;
        let at = now()?;
        let presence = match &self.history {
            Some(h) => h
                .after(at, hook_presence::Ensure::Skipped, false)
                .map_err(unavailable)?,
            None => self.engine_source()?.presence(self.fence.service, at)?,
        };
        self.recheck()?;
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
        self.fence.check(self.deadline)?;
        if let Some(history) = &self.history {
            history.recheck(now()?).map_err(unavailable)?;
        }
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
        self.fence.expected = Some(p);
        self.recheck()
    }
    pub fn adopt(&mut self, c: consumers::Pin) -> Result<()> {
        let (bound, p) = self.fence.bound.take().ok_or(Refusal::Conflict)?;
        if bound != c || c.key() != &self.key {
            return Err(Refusal::Conflict);
        }
        self.fence.expected = Some(p.clone());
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
