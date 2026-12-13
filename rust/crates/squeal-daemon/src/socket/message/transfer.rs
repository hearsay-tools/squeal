//! Two private Slow messages. Never log the fields or derive Debug here.
mod exchange;
pub(in crate::socket) use exchange::receive;
#[allow(unused_imports, reason = "032-233: private caller not joined yet")]
pub(crate) use exchange::send;
#[cfg(test)]
mod tests;
use super::{VERSION, args, envelope, invalid, settings, transport};
use crate::{
    observer_data::{
        clock::{clock_bytes, read_clock},
        progress::MAX_PROGRESS,
    },
    observer_proof::{Echo, Nonce, Opening},
    observer_time::Evidence,
    socket::{Refusal, Settings, native},
};
use squeal_hooks::{Action, Event, Hook, Reply as HookReply};
use squeal_json::{Value, array, object};
use squeal_keys::digest::hex;
use std::io;

pub(super) const OPEN: u8 = 13;
pub(super) const FINISH: u8 = 14;

/// Opaque outside the crate. Err is a recognizable nonce with invalid
/// material: deliver it to the same consuming handler, never retry it.
pub struct Incoming(pub(crate) Result<Message, Nonce>);

fn binary(v: &Value, size: std::ops::RangeInclusive<usize>) -> io::Result<Vec<u8>> {
    let text = v.as_str().ok_or_else(invalid)?;
    let (pairs, rest) = text.as_bytes().as_chunks::<2>();
    if !rest.is_empty() || !size.contains(&pairs.len()) {
        return Err(invalid());
    }
    let digit = |b| match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        _ => Err(invalid()),
    };
    pairs
        .iter()
        .map(|&[a, b]| Ok(digit(a)? << 4 | digit(b)?))
        .collect()
}

fn fixed<const N: usize>(v: &Value) -> io::Result<[u8; N]> {
    binary(v, N..=N)?.try_into().map_err(|_| invalid())
}

pub(crate) struct Open {
    pub settings: Settings,
    pub hook: Hook,
    pub clock: Evidence,
    pub secret: [u8; 32],
    pub opening: Opening,
}

pub(crate) struct Finish {
    pub nonce: Nonce,
    pub secret: [u8; 32],
    pub progress: Vec<u8>,
}

pub(crate) enum Message {
    Open(Box<Open>),
    Finish(Finish),
}

fn slow(hook: &Hook) -> io::Result<u64> {
    let Action::Prepare(p) = &hook.action else {
        return Err(invalid());
    };
    if hook.agent != "main"
        || hook.session.as_str().is_none()
        || p.generation.is_some()
        || !matches!(p.event, Event::StopSlow { guarded: false })
    {
        return Err(invalid());
    }
    u64::try_from(p.started_ms).map_err(|_| invalid())
}

impl Open {
    fn decode(fields: &[Value]) -> io::Result<Self> {
        let (settings, tail) = settings::split(fields)?;
        let [payload, clock, secret, digest] = args(tail)? else {
            return Err(invalid());
        };
        let clock = read_clock(&fixed::<64>(clock)?).ok_or_else(invalid)?;
        let hook = Hook::decode(payload).map_err(|_| invalid())?;
        if slow(&hook)?.min(clock.epoch_ms) != clock.started_ms {
            return Err(invalid());
        }
        Ok(Self {
            settings,
            hook,
            clock,
            secret: fixed(secret)?,
            opening: Opening(fixed(digest)?),
        })
    }
}

impl Message {
    /// The frame limit includes the four length bytes as well as tag and JSON.
    pub(crate) fn encode(
        &self,
        clone: &str,
        server: &str,
        now: i64,
        expires: i64,
    ) -> io::Result<Vec<u8>> {
        let (tag, params) = match self {
            Self::Open(o) => (
                OPEN,
                o.settings.params(array![
                    o.hook.encode().map_err(|_| invalid())?,
                    hex(&clock_bytes(o.clock).ok_or_else(invalid)?),
                    hex(&o.secret),
                    hex(&o.opening.0)
                ])?,
            ),
            Self::Finish(f) => {
                if !(1..=MAX_PROGRESS).contains(&f.progress.len()) {
                    return Err(invalid());
                }
                (
                    FINISH,
                    array![hex(&f.nonce.0), hex(&f.secret), hex(&f.progress)],
                )
            }
        };
        let body = array![1, VERSION, clone, server, expires, params];
        let frame = transport::command(tag, &body)?;
        if frame.len() > transport::MAX_REQUEST {
            return Err(invalid());
        }
        Frame::checked(tag, body, clone, server, now)?.decode()?;
        Ok(frame)
    }
}

/// Valid envelope only. Recognizing a Finish nonce is independent of
/// accepting its material. Even a missing or extra field must fail decode.
pub(crate) struct Frame {
    tag: u8,
    body: Value,
    pub expires: i64,
}

impl Frame {
    pub(crate) fn parse(bytes: &[u8], clone: &str, server: &str, now: i64) -> io::Result<Self> {
        let Some((header, body)) = bytes.split_first_chunk::<4>() else {
            return Err(invalid());
        };
        let [tag @ (OPEN | FINISH), json @ ..] = body else {
            return Err(invalid());
        };
        if bytes.len() > transport::MAX_REQUEST
            || u32::from_be_bytes(*header) as usize != body.len()
        {
            return Err(invalid());
        }
        Self::checked(*tag, transport::parse(json)?, clone, server, now)
    }

    fn checked(tag: u8, body: Value, clone: &str, server: &str, now: i64) -> io::Result<Self> {
        let (expires, _) = envelope(&body, clone, server)?;
        if clone.len() != 16
            || server.len() != 32
            || !clone
                .bytes()
                .chain(server.bytes())
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            || now < 0
            || !matches!(expires.checked_sub(now), Some(1..=2000))
        {
            return Err(invalid());
        }
        Ok(Self { tag, body, expires })
    }

    pub(crate) fn nonce(&self) -> Option<Nonce> {
        if self.tag != FINISH {
            return None;
        }
        Some(Nonce(fixed(self.body[5].as_array()?.first()?).ok()?))
    }

    pub(super) fn incoming(&self) -> io::Result<Incoming> {
        match self.decode() {
            Ok(message) => Ok(Incoming(Ok(message))),
            Err(error) => self.nonce().map(|n| Incoming(Err(n))).ok_or(error),
        }
    }

    pub(crate) fn decode(&self) -> io::Result<Message> {
        let fields = args(&self.body[5])?;
        match (self.tag, fields) {
            (OPEN, _) => Ok(Message::Open(Box::new(Open::decode(fields)?))),
            (FINISH, [nonce, secret, progress]) => Ok(Message::Finish(Finish {
                nonce: Nonce(fixed(nonce)?),
                secret: fixed(secret)?,
                progress: binary(progress, 1..=MAX_PROGRESS)?,
            })),
            _ => Err(invalid()),
        }
    }
}

#[cfg_attr(
    not(test),
    allow(dead_code, reason = "032-233: service still refuses Open")
)]
pub(crate) fn echo(value: &Echo) -> Value {
    object! {"echo" => array![hex(&value.nonce.0),hex(&value.opening.0)]}
}

pub(crate) fn read_echo(value: &Value) -> io::Result<Echo> {
    if value.as_object().is_none_or(|o| o.len() != 1) {
        return Err(invalid());
    }
    let [nonce, digest] = args(&value["echo"])? else {
        return Err(invalid());
    };
    Ok(Echo {
        nonce: Nonce(fixed(nonce)?),
        opening: Opening(fixed(digest)?),
    })
}

/// The ordinary native Hook success object. Do not select a route or a
/// generation from the reply. No stamp, clock or proof goes in the object.
pub(crate) struct FinishReply<'a> {
    pub hook: &'a Hook,
    pub route: &'a native::Route,
    pub stamp: &'a native::Stamp,
}

impl FinishReply<'_> {
    fn operation(&self) -> Result<native::Operation, Refusal> {
        slow(self.hook).map_err(|_| Refusal::Invalid)?;
        let engine = match self.route {
            native::Route::Engine(id) => Some(id.clone()),
            native::Route::History(_) | native::Route::Unbound => None,
            native::Route::Private => return Err(Refusal::Invalid),
        };
        Ok(native::Operation::Admit {
            engine,
            prior: native::Prior::Expected(self.stamp.clone()),
        })
    }

    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "032-233: service still refuses Finish")
    )]
    pub(crate) fn encode(&self, reply: HookReply) -> Result<Value, Refusal> {
        native::Reply::Hook {
            route: self.route.clone(),
            reply,
        }
        .encode(&self.operation()?, self.hook)
    }

    pub(crate) fn decode(&self, value: &Value) -> Result<HookReply, Refusal> {
        match native::Reply::decode(&self.operation()?, self.hook, value)? {
            native::Reply::Hook { route, reply } if route == *self.route => Ok(reply),
            _ => Err(Refusal::Invalid),
        }
    }
}

// Finish does not repeat the original hook or stamp. The transport can
// reject impossible families, but only the retained inputs can narrow this
// to the actual harness, generation and any already selected engine.
fn target(value: &Value) -> Result<native::Route, Refusal> {
    let id = value["native"][1].as_str().ok_or(Refusal::Invalid)?;
    match id {
        "unbound" => Ok(native::Route::Unbound),
        _ if native::history(id) => Ok(native::Route::History(id.into())),
        _ if native::hex(id) => Ok(native::Route::Engine(id.into())),
        _ => Err(Refusal::Invalid),
    }
}

pub(super) fn check_finish(value: &Value) -> Result<(), Refusal> {
    use native::Route;
    use squeal_hooks::Answer;
    if value.as_object().is_none_or(|o| o.len() != 1) {
        return Err(Refusal::Invalid);
    }
    let [tag, _, payload] = args(&value["native"]).map_err(|_| Refusal::Invalid)? else {
        return Err(Refusal::Invalid);
    };
    if *tag != "admit" {
        return Err(Refusal::Invalid);
    }
    match (target(value)?, HookReply::decode(payload)?) {
        (Route::Unbound | Route::Engine(_), HookReply::Pending { .. }) => Ok(()),
        (
            Route::History(_) | Route::Engine(_),
            HookReply::Answer {
                generation: Some(_),
                report,
                answer,
            },
        ) if matches!(answer, Answer::Block(_) | Answer::Continue(_))
            || matches!(answer, Answer::Silent) && report.is_none() =>
        {
            Ok(())
        }
        _ => Err(Refusal::Invalid),
    }
}
