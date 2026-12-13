use super::*;
use crate::registration::Handle;
use rusqlite::{Result, Transaction};
use squeal_store::repos::Registration;

pub(super) enum Check {
    Stop(Box<stop_facts::Guard>),
    News(Box<test_news::Guard>, Option<Registration>),
}

/// Transfer only to an immediate writer. At a held vote use just the held bundle.
pub struct Guard {
    external: External,
    fresh: Option<hook_view::Guard>,
    pending: Option<Handle>,
    pin: Pin,
    end: Instant,
    check: Check,
}
impl Guard {
    pub(super) fn new(
        req: &Request<'_>,
        mode: Mode<'_>,
        fresh: Option<hook_view::Guard>,
        external: External,
        check: Check,
    ) -> Self {
        let pending = match mode {
            Mode::Pending(o) => Some(o.handle().clone()),
            _ => None,
        };
        Self {
            external,
            fresh,
            pending,
            pin: req.pin.clone(),
            end: req.end,
            check,
        }
    }
    pub fn external(&self) -> &External {
        &self.external
    }

    /// In the main writer, alongside the authority's original turn and lease checks.
    pub fn revalidate(&self, tx: &Transaction<'_>) -> Result<bool> {
        if Instant::now() >= self.end
            || self.pending.as_ref().is_some_and(|h| h.live().is_err())
            || !self.pin.current(tx)?
        {
            return Ok(false);
        }
        if let Some(g) = &self.fresh
            && !g.revalidate(tx)?
        {
            return Ok(false);
        }
        let valid = match &self.check {
            Check::Stop(g) => g.revalidate(tx, &self.external)?,
            Check::News(tests, since) => {
                (self.fresh.is_some() || tests.revalidate(tx)?)
                    && stop_facts::code_seen_up_to(tx, self.pin.key())? == *since
            }
        };
        Ok(valid && Instant::now() < self.end)
    }
}

impl Step<'_> {
    /// No transaction, reservation-map lock or external wait may surround this call.
    pub fn recheck(&self) -> io::Result<()> {
        let g = &self.guard;
        if Instant::now() >= g.end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let root = self.mode.environment().root();
        self.scratch.validate_root(root)?;
        if let Some(f) = &self.facts
            && !f.recheck_sides(
                self.scratch,
                self.at,
                self.display
                    .command
                    .as_str()
                    .ok_or(io::ErrorKind::InvalidInput)?,
            )?
        {
            return Err(io::Error::other("Stop side evidence changed"));
        }
        if let Some(old) = self.existing
            && g.external.existing(self.scratch, &g.pin, g.end)? != *old
        {
            return Err(io::Error::other("edited paths changed"));
        }
        match self.mode {
            Mode::Fresh(owner) => g
                .fresh
                .as_ref()
                .ok_or(io::ErrorKind::InvalidData)?
                .confirm(owner)?,
            Mode::Pending(owner) => {
                hook_view::check_policy(root, g.external.policy())?;
                if Some(&owner.inspect(g.end)?) != self.pending.as_ref() {
                    return Err(io::Error::other("inspection changed"));
                }
            }
            Mode::History(_) | Mode::RecordedStop(_) => {
                hook_view::check_policy(root, g.external.policy())?
            }
        }
        if !writer::snapshot(self.scratch, StoreKind::Main, |tx| g.revalidate(tx))? {
            return Err(io::Error::other("main evidence changed"));
        }
        Ok(())
    }
}
