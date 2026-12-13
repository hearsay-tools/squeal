//! The two legs share the original Ready pin, Window and epoch expiry. Only
//! the verified Echo can release the second secret and the frozen progress.
use super::{
    Finish, FinishReply, Frame, Incoming, Message, Open, Refusal, Value, args, invalid, native,
    read_echo,
};
use crate::{
    observer_proof::{Frozen, Window},
    socket::{
        Lifecycle, Pong, Request, Scratch, check, client,
        message::{Expected, now_ms},
        native::{Route, Stamp},
    },
};
use squeal_hooks::{Answer, Reply};
use std::{
    io,
    time::{Duration, Instant},
};

pub(in crate::socket) fn receive(
    bytes: &[u8],
    scratch: &Scratch,
    server: &str,
    receive_by: Instant,
) -> io::Result<(Request, Instant)> {
    let start = Instant::now();
    let now = now_ms()?;
    let frame = Frame::parse(bytes, scratch.clone_id(), server, now)?;
    let by = start + Duration::from_millis((frame.expires - now) as u64);
    let incoming = frame.incoming()?;
    // The desk validates Open's root. Finish carries no root; revalidate
    // scratch here. The consumer must check the retained root after take.
    if !matches!(incoming, Incoming(Ok(Message::Open(_)))) {
        scratch.socket()?;
    }
    Ok((Request::Transfer(incoming), by.min(receive_by)))
}

/// The stamp and optional prior route are local comparisons, never wire
/// inputs. Use the same Window for freezing and sending. Check cancellation
/// before each exchange. It cannot retract a leg in flight. Never replay.
#[cfg_attr(
    not(any(test, feature = "daemon-allocator")),
    allow(
        dead_code,
        reason = "only the inherited daemon child initiates a transfer"
    )
)]
pub(crate) fn send(
    scratch: &Scratch,
    owner: &Pong,
    window: Window,
    open: Open,
    frozen: Frozen<'_>,
    (stamp, selected): (&Stamp, Option<&Route>),
    active: impl Fn() -> io::Result<()>,
) -> io::Result<Result<(Route, Reply), Refusal>> {
    let by = window.deadline();
    check(by)?;
    if owner.lifecycle != Lifecycle::Ready
        || open.opening != frozen.opening()
        || stamp.leave.is_some()
        || Stamp::read(&stamp.value()).is_none()
        || matches!(selected, Some(Route::Private))
    {
        return Err(invalid());
    }
    let server = &owner.incarnation;
    let now = now_ms()?;
    let remaining = by.saturating_duration_since(Instant::now()).as_millis() as i64;
    let expires = now.checked_add(remaining).ok_or_else(invalid)?;
    let call = |message: &Message, expected| {
        check(by)?;
        let data = message.encode(scratch.clone_id(), server, now_ms()?, expires)?;
        active()?;
        client::checked_exchange(scratch, owner, &data, expected, by)
    };
    let opening = open.opening;
    scratch.validate_root(&open.settings.root)?;
    let first = Message::Open(Box::new(open));
    let value = match call(&first, Expected::Echo(opening))? {
        Ok(value) => value,
        Err(reason) => return Ok(Err(reason)),
    };
    let Message::Open(open) = first else {
        unreachable!()
    };
    let f = frozen
        .answer(server, read_echo(&value)?)
        .ok_or_else(invalid)?;
    scratch.validate_root(&open.settings.root)?;
    let finish = Message::Finish(Finish {
        nonce: f.nonce,
        secret: f.secret,
        progress: f.progress.to_vec(),
    });
    let value = match call(&finish, Expected::Finish)? {
        Ok(value) => value,
        Err(reason) => return Ok(Err(reason)),
    };
    let route = target(&value).map_err(|_| invalid())?;
    if selected.is_some_and(|expected| *expected != route) {
        return Err(invalid());
    }
    let reply = FinishReply {
        hook: &open.hook,
        stamp,
        route: &route,
    }
    .decode(&value)
    .map_err(|_| invalid())?;
    check(by)?;
    Ok(Ok((route, reply)))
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

pub(in crate::socket::message) fn check_finish(value: &Value) -> Result<(), Refusal> {
    if value.as_object().is_none_or(|o| o.len() != 1) {
        return Err(Refusal::Invalid);
    }
    let [tag, _, payload] = args(&value["native"]).map_err(|_| Refusal::Invalid)? else {
        return Err(Refusal::Invalid);
    };
    if *tag != "admit" {
        return Err(Refusal::Invalid);
    }
    match (target(value)?, Reply::decode(payload)?) {
        (Route::Unbound | Route::Engine(_), Reply::Pending { .. }) => Ok(()),
        (
            Route::History(_) | Route::Engine(_),
            Reply::Answer {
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
