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
    let stamp = decode(&pin.generation.0, row.get(&pin.key.slot()))?;
    if stamp.map(|s| s.at) != value.map(time).transpose()? {
        return Err(Error::InvalidQuery);
    }
    Ok(stamp)
}

pub(super) fn decode(generation: &str, value: Option<&Value>) -> Result<Option<Stamp>> {
    let Some(value) = value else { return Ok(None) };
    let raw = value.as_str().ok_or(Error::InvalidQuery)?;
    let (marker, time) = raw.split_once(':').ok_or(Error::InvalidQuery)?;
    let at = time
        .parse::<i64>()
        .ok()
        .filter(|n| (0..=squeal_json::MAX_SAFE_INTEGER).contains(n))
        .ok_or(Error::InvalidQuery)?;
    let nonce = marker
        .strip_prefix(generation)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(Error::InvalidQuery)?;
    if time != at.to_string() || !crate::primitives::valid_token(nonce) {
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
