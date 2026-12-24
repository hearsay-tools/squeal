//! Native Open compares the first observation, never a later lookup. Neither
//! variant conveys a receipt or permission to enroll a replacement.
use crate::{
    consumers::{self, Absence, Key, Pin},
    socket::native::Stamp,
};
use rusqlite::{Result, Transaction};
use squeal_hooks::Harness;

/// The selected engine, or explicit engine absence with an optional peer pin.
#[derive(Clone, Copy)]
pub enum OpenTarget<'a> {
    Engine(&'a str),
    Inactive { history: Option<&'a str> },
}

#[derive(Clone, PartialEq, Eq)]
pub enum OpenPrior {
    Present(Stamp),
    Absent(Harness, Absence),
}

impl OpenPrior {
    /// Capture in the preflight transaction, alongside local pin resolution.
    /// A missing store or an earlier null stamp is not an absence fence.
    pub fn capture(
        tx: &Transaction<'_>,
        key: &Key,
        local: Option<&Pin>,
        harness: Harness,
    ) -> Result<Self> {
        match consumers::preflight(tx, key, local, harness)? {
            Some(stamp) => Ok(Self::Present(stamp)),
            None => key
                .absence(tx)?
                .map(|a| Self::Absent(harness, a))
                .ok_or(rusqlite::Error::InvalidQuery),
        }
    }

    pub(super) fn matches(
        &self,
        tx: &Transaction<'_>,
        key: &Key,
        local: Option<&Pin>,
        harness: Harness,
    ) -> Result<bool> {
        match (self, local) {
            (Self::Absent(original, absence), None) if harness == *original => {
                absence.current(tx, key)
            }
            (Self::Present(expected), Some(pin)) if pin.harness(tx)? == harness => {
                Ok(&pin.turn_stamp(tx)?.stamp(None) == expected)
            }
            _ => Ok(false),
        }
    }
}
