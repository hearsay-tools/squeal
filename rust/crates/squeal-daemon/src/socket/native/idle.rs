//! A completed, unbound Claude observation. Not a Hook success, wait ID,
//! continuation or vote. Only this pair's caller can use it to sleep.
use super::{Operation, Prior, Stamp, hex};
use crate::socket::{Request, invalid, transport};
use squeal_hooks::{Action, Event, Harness};
use squeal_json::Value;
use std::{io, time::Duration};

pub(crate) fn expected<'a>(token: &str, request: &'a Request) -> io::Result<&'a Stamp> {
    let Request::Native {
        op:
            op @ Operation::Admit {
                engine: None,
                prior: Prior::Expected(stamp),
            },
        hook,
        ..
    } = request
    else {
        return Err(invalid());
    };
    if !hex(token)
        || !op.valid_for(hook)
        || hook.harness != Harness::ClaudeCode
        || hook.agent != "main"
        || !matches!(&hook.action, Action::Prepare(p) if matches!(p.event, Event::Wait { .. }) && p.generation.as_ref() == Some(&stamp.generation))
    {
        return Err(invalid());
    }
    Ok(stamp)
}

#[cfg(feature = "daemon-allocator")]
pub(crate) fn encode(token: &str, request: &Request, delay: Duration) -> io::Result<Vec<u8>> {
    let stamp = expected(token, request)?;
    if delay.is_zero() || delay > Duration::from_millis(250) {
        return Err(invalid());
    }
    let ms = delay.as_nanos().div_ceil(1_000_000) as i64;
    transport::frame(
        &squeal_json::array!["idleDelay", token, stamp.value(), ms],
        256,
    )
}

pub(crate) fn decode(token: &str, request: &Request, body: &[u8]) -> io::Result<Option<Duration>> {
    // Normal 149 replies (including refusals) begin [1,...]. Its decoder
    // rejects this distinct frame on every other operation and route.
    if !body.starts_with(b"[\"idleDelay\",") {
        return Ok(None);
    }
    if body.len() > 256 {
        return Err(invalid());
    }
    let stamp = expected(token, request)?;
    let value = transport::parse(body)?;
    let [_, nonce, prior, Value::Int(ms @ 1..=250)] =
        value.as_array().ok_or_else(invalid)?.as_slice()
    else {
        return Err(invalid());
    };
    if *nonce != token || *prior != stamp.value() {
        return Err(invalid());
    }
    Ok(Some(Duration::from_millis(*ms as u64)))
}
