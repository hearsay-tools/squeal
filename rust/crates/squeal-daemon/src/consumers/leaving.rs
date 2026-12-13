//! The public `{at}` can repeat even within a single active turn. Only the
//! scratch writer assigns the identity of each successful mark.
use super::{Change, Key, Pin, Slot, apply, slots, stamp};
use rusqlite::{Error, Result, Transaction};
use squeal_json::{Value, object};

const PREFIX: &str = "dev.consumer-leave:";

/// A comparison condition, not receipt authority. Retain the original pin and
/// turn separately. The marker contains the generation and a 128-bit nonce.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct LeaveStamp(pub(super) stamp::Stamp);

impl LeaveStamp {
    pub(super) fn native(&self) -> crate::socket::native::Leave {
        crate::socket::native::Leave {
            at: self.at(),
            nonce: self.0.nonce().to_owned(),
        }
    }

    pub fn at(&self) -> i64 {
        self.0.at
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
        Ok(read(tx, self, Slot::Leaving.get(tx, &self.key)?.as_ref())?.map(LeaveStamp))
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
) -> Result<Option<stamp::Stamp>> {
    stamp::read(tx, pin, PREFIX, value)
}

pub(super) fn mark(tx: &Transaction<'_>, pin: &Pin, at: i64) -> Result<()> {
    stamp::mint(tx, pin, PREFIX, at)?;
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
