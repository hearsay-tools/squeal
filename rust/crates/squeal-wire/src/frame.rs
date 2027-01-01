use crate::{Message, WireError};
use squeal_json::Value;

pub const MARKER: &str = "\u{1}squeal-runner-host ";

/// Local stack bound, not a protocol version. Counts all arrays and objects,
/// including the message envelope. See NOTES.md.
pub const MAX_DEPTH: usize = 128;

/// Compact JSON with the marker and LF. Consume the payload to avoid copying
/// large tree writes or coverage tables into the envelope.
pub fn encode_line(message: Message) -> Result<String, WireError> {
    let value = message.into_json();
    check_value(&value, MAX_DEPTH)?;
    Ok(format!("{MARKER}{value}\n"))
}

fn check_value(value: &Value, remaining: usize) -> Result<(), WireError> {
    match value {
        Value::Object(_) | Value::Array(_) if remaining == 0 => Err(WireError::Depth),
        Value::Object(obj) => obj
            .iter()
            .try_for_each(|(_, item)| check_value(item, remaining - 1)),
        Value::Array(items) => items
            .iter()
            .try_for_each(|item| check_value(item, remaining - 1)),
        _ => Ok(()),
    }
}

/// Split on LF before decoding UTF-8. Only scan new bytes for a newline;
/// search the whole line for the first marker once, when it is complete.
#[derive(Default)]
pub struct LineReader {
    pending: Vec<u8>,
}

impl LineReader {
    /// A partial line stays pending. Discard the stream after a malformed frame.
    pub fn push(&mut self, chunk: &[u8]) -> Result<Vec<Message>, WireError> {
        let mut messages = vec![];
        for part in chunk.split_inclusive(|b| *b == b'\n') {
            let Some(line) = part.strip_suffix(b"\n") else {
                self.pending.extend_from_slice(part);
                break;
            };
            let mut pending = std::mem::take(&mut self.pending);
            let line = if pending.is_empty() {
                line
            } else {
                pending.extend_from_slice(line);
                &pending
            };
            if let Some(message) = decode_line(line)? {
                messages.push(message);
            }
        }
        Ok(messages)
    }
}

fn decode_line(line: &[u8]) -> Result<Option<Message>, WireError> {
    let Some(at) = line
        .windows(MARKER.len())
        .position(|w| w == MARKER.as_bytes())
    else {
        return Ok(None);
    };
    let text = std::str::from_utf8(&line[at + MARKER.len()..]).map_err(WireError::Utf8)?;
    let value = squeal_json::parse_within(text, MAX_DEPTH).map_err(|e| match e.too_deep() {
        true => WireError::Depth,
        false => WireError::Json(e),
    })?;
    Message::decode(value).map(Some)
}
