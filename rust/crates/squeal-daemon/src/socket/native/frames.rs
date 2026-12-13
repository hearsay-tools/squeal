//! Inherited pair adapter. Send full frames, receive the bounded body after
//! `transport::read_body`. The pair owner retains the exact request until reply.
use super::{Expected, Operation, Reply, hex};
use crate::socket::{Refusal, Request, Scratch, check, invalid, message, transport};
use squeal_hooks::Hook;
use std::{io, time::Instant};

fn private<'a>(token: &str, request: &'a Request) -> io::Result<(&'a Operation, &'a Hook)> {
    let Request::Native { op, hook, .. } = request else {
        return Err(invalid());
    };
    if !hex(token)
        || !op.valid_for(hook)
        || matches!(
            op,
            Operation::Control { .. }
                | Operation::Admit {
                    engine: Some(_),
                    ..
                }
        )
    {
        return Err(invalid());
    }
    Ok((op, hook))
}

pub fn encode_request(
    scratch: &Scratch,
    token: &str,
    request: &Request,
    end: Instant,
) -> io::Result<Vec<u8>> {
    check(end)?;
    private(token, request)?;
    request.packet_on(scratch.clone_id(), token, end, true)
}

pub fn decode_request(
    scratch: &Scratch,
    token: &str,
    body: &[u8],
) -> io::Result<(Request, Instant)> {
    if !hex(token) || body.len() > transport::MAX_REQUEST {
        return Err(invalid());
    }
    let [message::NATIVE, data @ ..] = body else {
        return Err(invalid());
    };
    let (request, end) = Request::decode_on(
        message::NATIVE,
        &transport::parse(data)?,
        scratch.clone_id(),
        token,
        true,
    )?;
    scratch.validate_root(request.hook_root().ok_or_else(invalid)?)?;
    check(end)?;
    Ok((request, end))
}

type Outcome = Result<Reply, Refusal>;

pub fn encode_reply(token: &str, request: &Request, outcome: Outcome) -> io::Result<Vec<u8>> {
    let (op, hook) = private(token, request)?;
    let reply = match outcome {
        Ok(r) => Ok(Expected::new(op, hook, true)
            .encode(&r)
            .map_err(|_| invalid())?),
        Err(reason) => Err(reason),
    };
    transport::frame(&message::response(token, reply), transport::MAX_REPLY)
}

pub fn decode_reply(token: &str, request: &Request, body: &[u8]) -> io::Result<Outcome> {
    let (op, hook) = private(token, request)?;
    if body.len() > transport::MAX_REPLY {
        return Err(invalid());
    }
    let reply = message::reply(token, transport::parse(body)?)?;
    match reply {
        Ok(value) => Ok(Ok(Expected::new(op, hook, true)
            .decode(&value)
            .map_err(|_| invalid())?)),
        Err(reason) => Ok(Err(reason)),
    }
}
