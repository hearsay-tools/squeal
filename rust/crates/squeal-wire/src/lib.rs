//! Runner-host protocol 1 (032 D3, D14). One marked line in either direction.
//! [`LineReader`] reads raw stdout chunks; [`encode_line`] writes one complete frame.
//! Correlate a [`Message::Reply`] by id before reading its value as [`HostStarted`].

mod client;
pub use client::{AFTER_CLOSE, BUNDLE_VERSION, Call, Cancel, Client, ClientError, Launch, Ring};

mod frame;
pub mod leftovers;
pub mod memory;
pub mod probe;
mod message;
pub mod runner;
mod start;
mod tags;
pub mod tree;

pub use frame::{LineReader, MARKER, MAX_DEPTH, encode_line};
pub use message::{Event, HostError, Message, Notice};
pub use start::{Adapter, Host, HostStart, HostStarted, HostValues, LeftOut, RootStat};
pub use tags::{HostRunner, Member, Method};

use squeal_json::{JsString, ParseError, Value};
use std::fmt;

pub const RUNNER_HOST_PROTOCOL: i64 = 1;

/// A broken frame, distinct from a well-formed negative reply ([`HostError`]).
#[derive(Debug, PartialEq, Eq)]
pub enum WireError {
    Utf8(std::str::Utf8Error),
    Json(ParseError),
    Depth,
    Invalid(&'static str),
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("runner host: ")?;
        match self {
            Self::Utf8(e) => e.fmt(f),
            Self::Json(e) => e.fmt(f),
            Self::Depth => write!(f, "frame nested deeper than {MAX_DEPTH} levels"),
            Self::Invalid(field) => write!(f, "invalid {field}"),
        }
    }
}

impl std::error::Error for WireError {}

fn integer(value: &Value, field: &'static str) -> Result<i64, WireError> {
    value.as_i64().ok_or(WireError::Invalid(field))
}

fn text(value: &Value, field: &'static str) -> Result<JsString, WireError> {
    value.as_js_str().cloned().ok_or(WireError::Invalid(field))
}

fn record(value: &Value, field: &'static str) -> Result<Value, WireError> {
    value.as_object().ok_or(WireError::Invalid(field))?;
    Ok(value.clone())
}
