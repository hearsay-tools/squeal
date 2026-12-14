//! A private pair can end at Ready instead of deciding. No engine request,
//! report, wait id or decision has been made. Only compare these inputs with
//! local evidence; the original Prepare and generation/turn stay with the caller.
use super::{Stamp, hex, invalid};
use crate::socket::transport;
use squeal_json::{MAX_SAFE_INTEGER, Value, array};
use std::io;

#[derive(Clone, PartialEq, Eq)]
pub struct SlowResume {
    pub policy: String,
    pub handoff: Option<String>,
    pub since_ms: Option<u64>,
    pub clean_head: Option<String>,
}

impl SlowResume {
    pub(super) fn value(&self) -> Value {
        array![
            &self.policy,
            self.handoff.as_ref(),
            self.since_ms.map(|ms| ms as i64),
            self.clean_head.as_ref()
        ]
    }

    pub(super) fn read(value: &Value) -> io::Result<Self> {
        let [policy, handoff, since, head] = value.as_array().ok_or_else(invalid)?.as_slice()
        else {
            return Err(invalid());
        };
        let lower_hex = |s: &str| s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        let policy = policy
            .as_str()
            .filter(|s| s.len() == 64 && lower_hex(s))
            .ok_or_else(invalid)?;
        let handoff = if handoff.is_null() {
            None
        } else {
            Some(
                handoff
                    .as_str()
                    .filter(|s| hex(s))
                    .ok_or_else(invalid)?
                    .into(),
            )
        };
        let since_ms = match since {
            Value::Null => None,
            Value::Int(n @ 0..=MAX_SAFE_INTEGER) if handoff.is_some() => Some(*n as u64),
            _ => return Err(invalid()),
        };
        let clean_head = if head.is_null() {
            None
        } else {
            let head = head
                .as_str()
                .filter(|s| handoff.is_some() && matches!(s.len(), 40 | 64) && lower_hex(s))
                .ok_or_else(invalid)?;
            Some(head.into())
        };
        Ok(Self {
            policy: policy.into(),
            handoff,
            since_ms,
            clean_head,
        })
    }

    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn redirect(&self, token: &str, owner: &str, stamp: &Stamp) -> io::Result<Vec<u8>> {
        transport::frame(
            &array!["resumeSlow", token, owner, stamp.value(), self.value()],
            512,
        )
    }

    pub(crate) fn decode(
        token: &str,
        stamp: &Stamp,
        body: &[u8],
    ) -> io::Result<Option<(String, Self)>> {
        if !body.starts_with(b"[\"resumeSlow\",") {
            return Ok(None);
        }
        if body.len() > 512 {
            return Err(invalid());
        }
        let value = transport::parse(body)?;
        let [_, nonce, owner, prior, data] = value.as_array().ok_or_else(invalid)?.as_slice()
        else {
            return Err(invalid());
        };
        if *nonce != token || *prior != stamp.value() {
            return Err(invalid());
        }
        Ok(Some((
            owner
                .as_str()
                .filter(|s| hex(s))
                .ok_or_else(invalid)?
                .into(),
            Self::read(data)?,
        )))
    }
}
