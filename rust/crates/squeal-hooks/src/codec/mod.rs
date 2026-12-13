use super::*;
use squeal_json::{MAX_SAFE_INTEGER, Value, array, to_string};

mod event;
mod reply;
mod request;

/// Map to the daemon's refusal; never echo a field or a parse error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Invalid,
    TooLarge,
}
use Error::*;
type Result<T> = std::result::Result<T, Error>;

fn fields(v: &Value) -> Result<&[Value]> {
    v.as_array().map(Vec::as_slice).ok_or(Invalid)
}
fn tagged(v: &Value) -> Result<(&str, &[Value])> {
    let (tag, rest) = fields(v)?.split_first().ok_or(Invalid)?;
    Ok((tag.as_str().ok_or(Invalid)?, rest))
}
fn optional<T>(v: &Value, read: impl FnOnce(&Value) -> Result<T>) -> Result<Option<T>> {
    if v.is_null() {
        Ok(None)
    } else {
        read(v).map(Some)
    }
}
fn flag(v: &Value) -> Result<bool> {
    v.as_bool().ok_or(Invalid)
}
fn integer(v: &Value) -> Result<i64> {
    v.as_i64()
        .filter(|n| (0..=MAX_SAFE_INTEGER).contains(n))
        .ok_or(Invalid)
}
fn bounded(v: &Value, max: u32) -> Result<u32> {
    let n = u32::try_from(integer(v)?).map_err(|_| Invalid)?;
    if n == 0 || n > max {
        return Err(Invalid);
    }
    Ok(n)
}
fn text(v: &Value, max: usize) -> Result<JsString> {
    let s = v.as_js_str().ok_or(Invalid)?;
    if s.len_utf16() > max {
        return Err(TooLarge);
    }
    Ok(s.clone())
}
fn nonempty(v: &Value, max: usize) -> Result<JsString> {
    let s = text(v, max)?;
    if s.is_empty() || s.units().any(|u| u == 0) {
        return Err(Invalid);
    }
    Ok(s)
}
fn token(v: &Value, prefix: char) -> Result<String> {
    let s = v.as_str().ok_or(Invalid)?;
    let hex = s.strip_prefix(prefix).ok_or(Invalid)?;
    if hex.len() != 32 || !hex.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f')) {
        return Err(Invalid);
    }
    Ok(s.into())
}
fn generation(v: &Value) -> Result<Generation> {
    token(v, 'g').map(Generation)
}
fn wait(v: &Value) -> Result<WaitId> {
    token(v, 'w').map(WaitId)
}
fn report(v: &Value) -> Result<ReportId> {
    token(v, 'r').map(ReportId)
}

// Only measure after checking the fixed, shallow grammar. Transport bounds the original frame.
fn size(v: &Value, max: usize) -> Result<()> {
    if to_string(v).len() > max {
        Err(TooLarge)
    } else {
        Ok(())
    }
}
