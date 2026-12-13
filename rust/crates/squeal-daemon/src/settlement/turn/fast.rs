//! Fast Stop decides after news preparation. Only a speaking delta keeps
//! its transaction open across that decision on the direct TS path.
use super::increment;
use crate::{
    consumers::{Change, LeaveStamp, Prior, Slot, Turn},
    settlement::{Bundle, Contact, bundle::ChildStop},
};
use rusqlite::{Error, Result, Transaction};

impl Bundle {
    /// A null Stop delta immediately preceding silent End must not briefly
    /// take an idle turn: that would retire the parallel waiting Stop's pin.
    /// Keep the exact idle prior until the guarded End replaces it.
    pub fn stay_idle_at_stop(mut self, tx: &Transaction<'_>) -> Result<Self> {
        let prior = self.consumer.read(tx, Slot::Turn)?;
        let takeover = self.turn.take().ok_or(Error::InvalidQuery)?;
        if self.contact != Contact::Seen
            || !self.advance
            || self.consumer.key().identity().agent_id != "main"
            || takeover.retained().2 != prior.stored()
            || self.consumer.turn(tx)?.idle.is_none()
        {
            return Err(Error::InvalidQuery);
        }
        self.advance = false;
        self.patches.push(prior.guard());
        Ok(self)
    }

    /// Charge one required main hold with the prepared Stop news, never
    /// separately. `check` revalidates the original decision in this snapshot.
    pub fn count_at_stop(
        mut self,
        tx: &Transaction<'_>,
        holds: u64,
        check: impl FnOnce(&Transaction<'_>) -> Result<bool>,
    ) -> Result<Self> {
        let (mut turn, leaving) = self.stop_prior(tx, check)?;
        if self.consumer.key().identity().agent_id != "main" || turn.holds as u64 != holds {
            return Err(Error::InvalidQuery);
        }
        turn.holds = increment(holds)?;
        // Replace, not append to, the idle takeover. Its pin rotation stays.
        turn.idle = None;
        self.turn = Some(self.consumer.patch(tx, Change::Turn(turn))?);
        self.patches.push(leaving.guard());
        Ok(self)
    }

    /// Compatibility for callers without a prelude stamp. Across ensure or
    /// any other handoff use clear_marked_at_stop instead.
    pub fn clear_at_stop(
        self,
        tx: &Transaction<'_>,
        leaving_at: i64,
        check: impl FnOnce(&Transaction<'_>) -> Result<bool>,
    ) -> Result<Self> {
        self.child_at_stop(tx, check, |stamp| stamp.at() == leaving_at, false)
    }

    /// A blocked child stays registered. Only acceptance clears this mark.
    pub fn clear_marked_at_stop(
        self,
        tx: &Transaction<'_>,
        stamp: LeaveStamp,
        check: impl FnOnce(&Transaction<'_>) -> Result<bool>,
    ) -> Result<Self> {
        self.child_at_stop(tx, check, |prior| prior == stamp, false)
    }

    /// Guard the prelude mark at acceptance and carry it through Settled for
    /// the lifecycle owner's separate conditional removal after draining.
    pub fn end_marked_child_after_acceptance(
        self,
        tx: &Transaction<'_>,
        stamp: LeaveStamp,
        check: impl FnOnce(&Transaction<'_>) -> Result<bool>,
    ) -> Result<Self> {
        self.child_at_stop(tx, check, |prior| prior == stamp, true)
    }

    fn child_at_stop(
        mut self,
        tx: &Transaction<'_>,
        check: impl FnOnce(&Transaction<'_>) -> Result<bool>,
        matches: impl FnOnce(LeaveStamp) -> bool,
        depart: bool,
    ) -> Result<Self> {
        let (_, leaving) = self.stop_prior(tx, check)?;
        let stamp = leaving.leave_stamp().ok_or(Error::InvalidQuery)?;
        if self.consumer.key().identity().agent_id == "main" || !matches(stamp) {
            return Err(Error::InvalidQuery);
        }
        if self.turn.is_none() {
            // heard_at_stop leaves an active turn alone. Bind it too.
            self.turn = Some(self.consumer.read(tx, Slot::Turn)?.guard());
        }
        self.child = Some(Box::new(ChildStop {
            leaving: if depart {
                leaving.guard()
            } else {
                leaving.clear()
            },
            depart: depart.then_some(stamp),
        }));
        Ok(self)
    }

    fn stop_prior(
        &self,
        tx: &Transaction<'_>,
        check: impl FnOnce(&Transaction<'_>) -> Result<bool>,
    ) -> Result<(Turn, Prior)> {
        if self.contact != Contact::Delivered
            || self.unmarked_end
            || self.child.is_some()
            || self
                .patches
                .iter()
                .any(|p| matches!(p.retained().1, Slot::Turn | Slot::Leaving))
            || !check(tx)?
        {
            return Err(Error::InvalidQuery);
        }
        let c = &self.consumer;
        let turn = c.turn(tx)?;
        if turn.idle.is_some() != self.advance || self.turn.is_some() != self.advance {
            return Err(Error::InvalidQuery);
        }
        if let Some(takeover) = &self.turn
            && takeover.retained().2 != c.read(tx, Slot::Turn)?.stored()
        {
            return Err(Error::InvalidQuery);
        }
        Ok((turn, c.read(tx, Slot::Leaving)?))
    }
}
