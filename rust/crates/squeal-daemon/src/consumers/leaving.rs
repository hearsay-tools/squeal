//! The public `{at}` can repeat even within a single active turn. Only the
//! scratch writer assigns the identity of each successful mark.
use super::{Change, Key, Pin, Slot, apply, slots};
use rusqlite::{Error, Result, Transaction};
use squeal_json::{Value, object};

const PREFIX: &str = "dev.consumer-leave:";

/// A comparison condition, not receipt authority. Retain the original pin and
/// turn separately. The marker contains the generation and a 128-bit nonce.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct LeaveStamp {
    marker: [u8; 66],
    at: i64,
}

impl LeaveStamp {
    pub(super) fn native(&self) -> crate::socket::native::Leave {
        // read() verified the entire marker as <generation>/<32 hex digits>.
        let nonce = &self.marker[self.marker.len() - 32..];
        crate::socket::native::Leave {
            at: self.at,
            nonce: nonce.iter().copied().map(char::from).collect(),
        }
    }

    pub fn at(&self) -> i64 {
        self.at
    }

    pub fn current(&self, tx: &Transaction<'_>, pin: &Pin) -> Result<bool> {
        Ok(pin.current(tx)? && pin.read_stamp(tx)? == Some(*self))
    }
}

impl Pin {
    /// Capture in the original decision snapshot. Missing half of a pair or
    /// malformed evidence is an error, not an unmarked consumer.
    pub fn leave_stamp(&self, tx: &Transaction<'_>) -> Result<Option<LeaveStamp>> {
        if !self.current(tx)? {
            return Err(Error::QueryReturnedNoRows);
        }
        self.read_stamp(tx)
    }

    fn read_stamp(&self, tx: &Transaction<'_>) -> Result<Option<LeaveStamp>> {
        read(tx, self, Slot::Leaving.get(tx, &self.key)?.as_ref())
    }

    /// Main writer prelude. Publish only the committed return value. Never
    /// recover it by reading the latest mark after the job finishes.
    pub fn mark_leaving(&self, tx: &Transaction<'_>, at: i64) -> Result<LeaveStamp> {
        if !apply(tx, &[self.patch(tx, Change::Leaving(at))?])? {
            return Err(Error::QueryReturnedNoRows);
        }
        self.read_stamp(tx)?.ok_or(Error::InvalidQuery)
    }
}

pub(super) fn read(
    tx: &Transaction<'_>,
    pin: &Pin,
    value: Option<&Value>,
) -> Result<Option<LeaveStamp>> {
    let row = slots::all(tx, &pin.key.meta(PREFIX))?;
    let (mark, raw) = match (value, row.get(&pin.key.slot())) {
        (None, None) => return Ok(None),
        (Some(Value::Object(mark)), Some(Value::String(raw))) if mark.len() == 1 => (mark, raw),
        _ => return Err(Error::InvalidQuery),
    };
    let at = mark
        .get("at")
        .and_then(Value::as_i64)
        .filter(|at| (0..=squeal_json::MAX_SAFE_INTEGER).contains(at))
        .ok_or(Error::InvalidQuery)?;
    let (marker, time) = raw
        .as_str()
        .and_then(|s| s.split_once(':'))
        .ok_or(Error::InvalidQuery)?;
    let nonce = marker
        .strip_prefix(&pin.generation.0)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(Error::InvalidQuery)?;
    if time != at.to_string()
        || nonce.len() != 32
        || !nonce
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return Err(Error::InvalidQuery);
    }
    Ok(Some(LeaveStamp {
        marker: marker
            .as_bytes()
            .try_into()
            .map_err(|_| Error::InvalidQuery)?,
        at,
    }))
}

pub(super) fn mark(tx: &Transaction<'_>, pin: &Pin, at: i64) -> Result<()> {
    let nonce: String = tx.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
    let stamp = format!("{}/{nonce}:{at}", pin.generation.0);
    slots::write(tx, &pin.key, PREFIX, Some(stamp.into()))?;
    slots::write(
        tx,
        &pin.key,
        Slot::Leaving.prefix(),
        Some(object! {"at"=>at}),
    )
}

pub(super) fn forget(tx: &Transaction<'_>, key: &Key) -> Result<()> {
    slots::write(tx, key, PREFIX, None)
}
