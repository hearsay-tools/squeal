//! Fast Stop decides after news preparation. Only a speaking delta keeps
//! its transaction open across that decision on the direct TS path.
use super::increment;
use crate::{
    consumers::{Change, Prior, Slot, Turn},
    settlement::{Bundle, Contact},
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

    /// A blocked child keeps its registration. Only acceptance clears the
    /// exact leaving mark set before ensure. `check` is as for count_at_stop.
    pub fn clear_at_stop(
        mut self,
        tx: &Transaction<'_>,
        leaving_at: i64,
        check: impl FnOnce(&Transaction<'_>) -> Result<bool>,
    ) -> Result<Self> {
        let (_, leaving) = self.stop_prior(tx, check)?;
        if self.consumer.key().identity().agent_id == "main"
            || leaving.stored().and_then(|v| v["at"].as_i64()) != Some(leaving_at)
        {
            return Err(Error::InvalidQuery);
        }
        if self.turn.is_none() {
            // heard_at_stop leaves an active turn alone. Bind it too.
            self.patches
                .push(self.consumer.read(tx, Slot::Turn)?.guard());
        }
        self.patches.push(leaving.clear());
        Ok(self)
    }

    fn stop_prior(
        &self,
        tx: &Transaction<'_>,
        check: impl FnOnce(&Transaction<'_>) -> Result<bool>,
    ) -> Result<(Turn, Prior)> {
        if self.contact != Contact::Delivered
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
