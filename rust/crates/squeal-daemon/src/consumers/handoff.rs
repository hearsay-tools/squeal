//! End replaces an accepted handoff without retiring an entry still waiting
//! for its first handoff. Neither the turn epoch nor the public idle bytes do that.
use super::{Key, Pin, Slot, slots, stamp};
use rusqlite::{Error, Result, Transaction};
use squeal_json::{Object, Value};
use std::collections::HashSet;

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

/// Between native owners, stable can set or clear the shared handoff without
/// updating our waiter stamp. Neither half alone authorizes a waiting Stop.
/// Drop only the unmatched handoff at live startup, keeping the turn and view.
pub(super) fn discard_unpaired(
    tx: &Transaction<'_>,
    keys: &[Key],
    generations: &Object,
) -> Result<()> {
    let public = keys[0].meta(Slot::Turn.prefix());
    let private = keys[0].meta(PREFIX);
    let (mut turns, stamps) = match (slots::all(tx, &public), slots::all(tx, &private)) {
        (Ok(turns), Ok(stamps)) => (turns, stamps),
        (Err(Error::InvalidQuery), _) | (_, Err(Error::InvalidQuery)) => return Ok(()),
        (Err(e), _) | (_, Err(e)) => return Err(e),
    };
    let mut removed = HashSet::new();
    let mut changed = false;
    for key in keys {
        let slot = key.slot();
        let Some(generation) = generations
            .get(&slot)
            .and_then(Value::as_str)
            .filter(|s| crate::primitives::valid_generation(s))
        else {
            continue;
        };
        let turn = turns.get(&slot);
        let Ok(at) = handoff(turn).and_then(|mark| mark.map(stamp::time).transpose()) else {
            continue;
        };
        let Ok(stamp) = stamp::decode(generation, stamps.get(&slot)) else {
            continue;
        };
        if stamp.map(|s| s.at) == at {
            continue;
        }
        if at.is_some()
            && let Some(fields) = turn.and_then(Value::as_object)
        {
            let kept: Object = fields
                .iter()
                .filter(|(k, _)| *k != "handoff")
                .map(|(k, v)| (k, v.clone()))
                .collect();
            turns.insert(slot.as_str(), kept);
            changed = true;
        }
        if stamp.is_some() {
            removed.insert(slot);
        }
    }
    if changed {
        slots::put(tx, &public, turns.into())?;
    }
    if !removed.is_empty() {
        slots::put(tx, &private, slots::without(&stamps, &removed).into())?;
    }
    Ok(())
}
