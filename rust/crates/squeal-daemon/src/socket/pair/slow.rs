//! The private Slow observer. The initial packet expires at admission, not
//! after the observation. Only this entry can outlive an ordinary pair.
use super::{LIMIT, Pair, REAP, invalid, sys, transport, valid_token};
use crate::{
    VERSION,
    scratch::Scratch,
    socket::{
        Lifecycle, Pong, Refusal, Request,
        native::{self, Operation, Prior, Route},
    },
};
use squeal_hooks::{Action, Event, Hook, Prepare, Reply as H};
use std::{
    io,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[cfg(feature = "daemon-allocator")]
pub(crate) mod observer;
#[cfg(feature = "daemon-allocator")]
pub use observer::inherited;

pub const ENTRY: &str = "private-slow";
const HOUR: Duration = Duration::from_secs(3600);

/// The observer is finished. Only a local held answer retains a pair.
/// On Ready use this exact server and operation for the first reply and
/// all subsequent controls. Do not send the Prepare again.
#[must_use]
pub enum First {
    Private {
        reply: H,
        held: Option<(Pair, Instant)>,
    },
    Ready {
        owner: Pong,
        op: Operation,
        reply: native::Reply,
    },
}

/// As in Pair::start, `token` is a fresh non-secret pair incarnation. Supply
/// the original entry deadline and keep it through output and live controls.
pub fn start(
    dev: &Path,
    scratch: &Scratch,
    anchor: &Path,
    token: &str,
    request: &Request,
    by: Instant,
    cancelled: &AtomicBool,
) -> io::Result<Result<First, Refusal>> {
    let now = Instant::now();
    let by = by.min(now + HOUR);
    let initial = by.min(now + LIMIT);
    active(cancelled, initial)?;
    prepare(request)?;
    let packet = native::encode_request(scratch, token, request, initial)?;
    let mut pair = Pair::spawn(dev, scratch, anchor, token, ENTRY, &packet, initial)?;
    active(cancelled, pair.io_by)?;
    transport::write(&mut pair.stream, &packet, pair.io_by)?;
    let end = by.checked_sub(REAP).ok_or(io::ErrorKind::TimedOut)?;
    // Wait only for the first byte on the long clock. A short header,
    // blocked output, verdict and normal reap share the last short budget.
    loop {
        active(cancelled, end)?;
        let mut fds = [sys::interest(&pair.stream, libc::POLLIN)];
        sys::poll(
            &mut fds,
            Some(end.min(Instant::now() + Duration::from_millis(25))),
        )?;
        if fds[0].revents != 0 {
            break;
        }
    }
    pair.by = by.min(Instant::now() + LIMIT);
    pair.io_by = pair.by.checked_sub(REAP).ok_or(io::ErrorKind::TimedOut)?;
    let body = transport::read_body(&mut pair.stream, transport::MAX_REPLY, pair.io_by)?;
    let result = if body.first() == Some(&b'{') {
        Ok(forwarded(scratch, token, request, &body)?)
    } else {
        match native::decode_reply(token, request, &body)? {
            Ok(native::Reply::Hook {
                route: Route::Private,
                reply,
            }) => {
                if matches!(
                    reply,
                    H::Answer {
                        report: Some(_),
                        ..
                    }
                ) {
                    active(cancelled, pair.io_by)?;
                    let end = pair.io_by;
                    return Ok(Ok(First::Private {
                        reply,
                        held: Some((pair, end)),
                    }));
                }
                Ok(First::Private { reply, held: None })
            }
            Err(reason) => Err(reason),
            _ => return Err(invalid()),
        }
    };
    pair.finish()?;
    Ok(result)
}

fn active(cancelled: &AtomicBool, end: Instant) -> io::Result<()> {
    if cancelled.load(Ordering::Acquire) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    if Instant::now() >= end {
        return Err(io::ErrorKind::TimedOut.into());
    }
    Ok(())
}

fn prepare(request: &Request) -> io::Result<(&Hook, &Prepare, &Prior)> {
    let Request::Native {
        op:
            Operation::Admit {
                engine: None,
                prior: prior @ Prior::Expected(stamp),
            },
        hook,
        ..
    } = request
    else {
        return Err(invalid());
    };
    let Action::Prepare(p) = &hook.action else {
        return Err(invalid());
    };
    if hook.agent != "main"
        || stamp.leave.is_some()
        || !matches!(p.event, Event::StopSlow { guarded: false })
    {
        return Err(invalid());
    }
    Ok((hook, p, prior))
}

// Only the inherited channel wraps a live success. The normal native decoder
// still checks the exact route, Expected generation and Slow answer family.
fn forwarded(scratch: &Scratch, token: &str, request: &Request, body: &[u8]) -> io::Result<First> {
    let (hook, _, prior) = prepare(request)?;
    let value = transport::parse(body)?;
    let [v, echo, version, clone, incarnation, engine, success] =
        value["ready"].as_array().ok_or_else(invalid)?.as_slice()
    else {
        return Err(invalid());
    };
    if value.as_object().is_none_or(|o| o.len() != 1)
        || *v != 1
        || *echo != token
        || *version != VERSION
        || *clone != scratch.clone_id()
    {
        return Err(invalid());
    }
    let id = incarnation
        .as_str()
        .filter(|s| valid_token(s))
        .ok_or_else(invalid)?;
    let engine = if engine.is_null() {
        None
    } else {
        Some(engine.as_str().ok_or_else(invalid)?.into())
    };
    let op = Operation::Admit {
        engine,
        prior: prior.clone(),
    };
    let reply = native::Reply::decode(&op, hook, success).map_err(|_| invalid())?;
    let owner = Pong {
        version: VERSION.into(),
        clone_id: scratch.clone_id().into(),
        incarnation: id.into(),
        lifecycle: Lifecycle::Ready,
    };
    Ok(First::Ready { owner, op, reply })
}
