//! End replaces an accepted handoff without retiring an entry still waiting
//! for its first handoff. Neither the turn epoch nor the public idle bytes do that.
use super::{Key, Pin, Slot, slots, stamp};
use rusqlite::{Error, Result, Transaction};
use squeal_json::Value;

const PREFIX: &str = "dev.consumer-handoff:";

/// Comparison evidence only. Keep the original consumer and turn separately.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct HandoffStamp(stamp::Stamp);

impl HandoffStamp {
    pub fn at(&self) -> i64 {
        self.0.at
    }

    pub fn generation(&self) -> &str {
        self.0.generation()
    }

    pub fn nonce(&self) -> &str {
        self.0.nonce()
    }

    pub fn current(&self, tx: &Transaction<'_>, pin: &Pin) -> Result<bool> {
        Ok(pin.current(tx)? && pin.read_handoff(tx)? == Some(*self))
    }
}

impl Pin {
    /// Capture in the snapshot that first accepts the idle handoff, not at
    /// RecordWait. A missing half is an error, never an invitation to rebind.
    pub fn handoff_stamp(&self, tx: &Transaction<'_>) -> Result<Option<HandoffStamp>> {
        if !self.current(tx)? {
            return Err(Error::QueryReturnedNoRows);
        }
        self.read_handoff(tx)
    }

    fn read_handoff(&self, tx: &Transaction<'_>) -> Result<Option<HandoffStamp>> {
        Ok(read(tx, self, Slot::Turn.get(tx, &self.key)?.as_ref())?.map(HandoffStamp))
    }
}

fn handoff(value: Option<&Value>) -> Result<Option<&Value>> {
    let Some(turn) = value else { return Ok(None) };
    let mark = turn.get("handoff");
    if mark.is_some() && turn["turn"] != "idle" {
        return Err(Error::InvalidQuery);
    }
    Ok(mark)
}

pub(super) fn read(
    tx: &Transaction<'_>,
    pin: &Pin,
    value: Option<&Value>,
) -> Result<Option<stamp::Stamp>> {
    stamp::read(tx, pin, PREFIX, handoff(value)?)
}

pub(super) fn write(
    tx: &Transaction<'_>,
    pin: &Pin,
    next: Option<Value>,
    prior: Option<stamp::Stamp>,
    end: bool,
) -> Result<()> {
    match handoff(next.as_ref())?.map(stamp::time).transpose()? {
        Some(at) if end || prior.map(|s| s.at) != Some(at) => stamp::mint(tx, pin, PREFIX, at)?,
        None if prior.is_some() => forget(tx, &pin.key)?,
        _ => {}
    }
    slots::write(tx, &pin.key, Slot::Turn.prefix(), next)
}

pub(super) fn forget(tx: &Transaction<'_>, key: &Key) -> Result<()> {
    slots::write(tx, key, PREFIX, None)
}
