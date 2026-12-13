//! Scratch identity shared by leaving and handoff marks. Neither public {at}
//! nor the enclosing consumer generation identifies one particular write.
use super::{Pin, slots};
use rusqlite::{Error, Result, Transaction};
use squeal_json::Value;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Stamp {
    marker: [u8; 66],
    pub at: i64,
}

impl Stamp {
    pub fn generation(&self) -> &str {
        std::str::from_utf8(&self.marker[..33]).expect("validated generation")
    }

    pub fn nonce(&self) -> &str {
        std::str::from_utf8(&self.marker[34..]).expect("validated nonce")
    }
}

pub(super) fn time(mark: &Value) -> Result<i64> {
    mark.as_object()
        .filter(|o| o.len() == 1)
        .and_then(|o| o.get("at"))
        .and_then(Value::as_i64)
        .filter(|at| (0..=squeal_json::MAX_SAFE_INTEGER).contains(at))
        .ok_or(Error::InvalidQuery)
}

pub(super) fn read(
    tx: &Transaction<'_>,
    pin: &Pin,
    prefix: &str,
    value: Option<&Value>,
) -> Result<Option<Stamp>> {
    let row = slots::all(tx, &pin.key.meta(prefix))?;
    let (at, raw) = match (value, row.get(&pin.key.slot())) {
        (None, None) => return Ok(None),
        (Some(mark), Some(Value::String(raw))) => (time(mark)?, raw),
        _ => return Err(Error::InvalidQuery),
    };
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
    Ok(Some(Stamp {
        marker: marker
            .as_bytes()
            .try_into()
            .map_err(|_| Error::InvalidQuery)?,
        at,
    }))
}

pub(super) fn mint(tx: &Transaction<'_>, pin: &Pin, prefix: &str, at: i64) -> Result<()> {
    let nonce: String = tx.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
    let stamp = format!("{}/{nonce}:{at}", pin.generation.0);
    slots::write(tx, &pin.key, prefix, Some(stamp.into()))
}
