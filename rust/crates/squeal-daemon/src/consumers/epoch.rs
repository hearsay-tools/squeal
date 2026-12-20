//! Scratch-only, separate from the TS turn bytes and from live receipt authority.
use super::{Key, LeaveStamp, Pin, slots};
use crate::socket::native::Stamp;
use rusqlite::{Error, Result, Transaction};
use squeal_json::Value;

pub(super) const PREFIX: &str = "dev.consumer-turn:";

/// Immutable pre-admission evidence. Not a wait token, a receipt or a way to
/// restore a live pin. Compare alongside the other decision inputs in Main.
#[derive(Clone, PartialEq, Eq)]
pub struct TurnStamp {
    pin: Pin,
    epoch: u64,
}

pub(super) fn seed(tx: &Transaction<'_>, key: &Key, generation: &str) -> Result<()> {
    slots::write(tx, key, PREFIX, Some(format!("{generation}:0").into()))
}

pub(super) fn forget(tx: &Transaction<'_>, key: &Key) -> Result<()> {
    slots::write(tx, key, PREFIX, None)
}

impl Pin {
    /// Capture in the snapshot used to read the turn. Never initialize on read,
    /// even for older scratch registrations without a stamp.
    pub fn turn_stamp(&self, tx: &Transaction<'_>) -> Result<TurnStamp> {
        let epoch = self.current_epoch(tx)?;
        Ok(TurnStamp {
            pin: self.clone(),
            epoch,
        })
    }

    /// Only after the rotation's conditional Main writes succeeded. Propagate
    /// failure out of the writer job so the turn itself rolls back too.
    pub(crate) fn advance_turn(&self, tx: &Transaction<'_>) -> Result<()> {
        let next = self
            .current_epoch(tx)?
            .checked_add(1)
            .ok_or(Error::InvalidQuery)?;
        let value = format!("{}:{next}", self.generation.0);
        slots::write(tx, &self.key, PREFIX, Some(value.into()))
    }

    fn current_epoch(&self, tx: &Transaction<'_>) -> Result<u64> {
        if !self.current(tx)? {
            return Err(Error::QueryReturnedNoRows);
        }
        self.epoch(tx)
    }

    fn epoch(&self, tx: &Transaction<'_>) -> Result<u64> {
        let row = slots::all(tx, &self.key.meta(PREFIX))?;
        // Decimal string, not a JSON number: adjacent u64s must stay distinct.
        let (generation, raw) = row
            .get(&self.key.slot())
            .and_then(Value::as_str)
            .and_then(|s| s.split_once(':'))
            .ok_or(Error::InvalidQuery)?;
        let epoch = raw.parse::<u64>().map_err(|_| Error::InvalidQuery)?;
        if generation != self.generation.0 || raw != epoch.to_string() {
            return Err(Error::InvalidQuery);
        }
        Ok(epoch)
    }
}

impl TurnStamp {
    pub(crate) fn consumer(&self) -> &Pin {
        &self.pin
    }

    pub(crate) fn stamp(&self, leave: Option<LeaveStamp>) -> Stamp {
        Stamp {
            generation: self.pin.generation().clone(),
            turn: self.epoch,
            leave: leave.map(|mark| mark.native()),
        }
    }

    /// False on departure, replacement or rotation. Missing or corrupt evidence
    /// for the still-registered generation is an error, never an initial turn.
    pub fn current(&self, tx: &Transaction<'_>) -> Result<bool> {
        Ok(self.pin.current(tx)? && self.pin.epoch(tx)? == self.epoch)
    }
}
