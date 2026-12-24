use super::message::Expected;
use super::transport::read_frame;
use super::{
    Lifecycle, Pong, Refusal, Reply, Request, Scratch, VERSION, check, invalid, message, sys,
    transport,
};
use std::io;
use std::os::unix::net::UnixStream;
use std::time::Instant;

fn open(scratch: &Scratch, deadline: Instant) -> io::Result<(UnixStream, Pong)> {
    check(deadline)?;
    let path = scratch.socket().map_err(io::Error::other)?;
    check(deadline)?;
    let mut stream = sys::connect(&path)?;
    let hello = read_frame(&mut stream, 512, deadline)?;
    let Some([v, version, id, incarnation, lifecycle]) = hello.as_array().map(Vec::as_slice) else {
        return Err(invalid());
    };
    let token = incarnation.as_str().ok_or_else(invalid)?;
    if *v != 1
        || version.as_str() != Some(VERSION)
        || id.as_str() != Some(scratch.clone_id())
        || !crate::primitives::valid_token(token)
    {
        return Err(invalid());
    }
    let lifecycle = match lifecycle.as_str() {
        Some("starting") => Lifecycle::Starting,
        Some("ready") => Lifecycle::Ready,
        Some("stopping") => Lifecycle::Stopping,
        _ => return Err(invalid()),
    };
    Ok((
        stream,
        Pong {
            version: VERSION.into(),
            clone_id: scratch.clone_id().into(),
            incarnation: token.into(),
            lifecycle,
        },
    ))
}

/// Returns a validated greeting only. Timeout and malformed replies are not absence.
pub fn ping(scratch: &Scratch, deadline: Instant) -> io::Result<Pong> {
    open(scratch, deadline).map(|(_, pong)| pong)
}

/// A validated server refusal is distinct from transport loss (outcome unknown).
pub fn call(
    scratch: &Scratch,
    owner: &Pong,
    request: &Request,
    deadline: Instant,
) -> io::Result<Reply> {
    check(deadline)?;
    let data = request
        .packet(scratch.clone_id(), &owner.incarnation, deadline)
        .map_err(|e| {
            if e.kind() == io::ErrorKind::InvalidData {
                io::ErrorKind::InvalidInput.into()
            } else {
                e
            }
        })?;
    checked_exchange(scratch, owner, &data, request, deadline)
}

/// 032 D16: what a Starting daemon answered SessionStart's intent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intended {
    /// Bounded intent kept by this incarnation. Not a registration, watch,
    /// consumer or delivery.
    Accepted,
    /// Confirmed nonacceptance: this same incarnation is already Ready.
    Ready,
}

/// One intent to the exact incarnation `owner` names. A Ready greeting of
/// that incarnation confirms nonacceptance without sending. A loss after
/// sending has an unknown outcome: never resend or rebind.
pub fn intend(
    scratch: &Scratch,
    owner: &Pong,
    request: &Request,
    deadline: Instant,
) -> io::Result<Result<Intended, Refusal>> {
    check(deadline)?;
    if !matches!(request, Request::Intend { .. }) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let data = request.packet(scratch.clone_id(), &owner.incarnation, deadline)?;
    let (stream, current) = open(scratch, deadline)?;
    if current.incarnation != owner.incarnation
        || current.version != owner.version
        || current.clone_id != owner.clone_id
    {
        return Err(invalid());
    }
    match current.lifecycle {
        Lifecycle::Ready => return Ok(Ok(Intended::Ready)),
        Lifecycle::Stopping => return Ok(Err(Refusal::Unavailable)),
        Lifecycle::Starting => (),
    }
    let reply = exchange(
        stream,
        &current.incarnation,
        &data,
        Expected::Service,
        deadline,
    )?;
    Ok(match reply {
        Ok(v) if v == squeal_json::object! {"intent" => "accepted"} => Ok(Intended::Accepted),
        Ok(v) if v == squeal_json::object! {"intent" => "ready"} => Ok(Intended::Ready),
        Ok(_) => return Err(invalid()),
        Err(why) => Err(why),
    })
}

pub(super) fn checked_exchange(
    scratch: &Scratch,
    owner: &Pong,
    data: &[u8],
    request: &Request,
    deadline: Instant,
) -> io::Result<Reply> {
    let (stream, current) = open(scratch, deadline)?;
    if current.incarnation != owner.incarnation
        || current.version != owner.version
        || current.clone_id != owner.clone_id
    {
        return Err(invalid());
    }
    let asks = match current.lifecycle {
        Lifecycle::Ready => true,
        // A stop also ends a start that waits for a store (032-592).
        Lifecycle::Starting => matches!(request, Request::Shutdown),
        Lifecycle::Stopping => false,
    };
    if !asks {
        return Ok(Err(Refusal::Unavailable));
    }
    let expected = Expected::for_request(request);
    exchange(stream, &current.incarnation, data, expected, deadline)
}

pub(super) fn exchange(
    mut stream: UnixStream,
    token: &str,
    data: &[u8],
    expected: Expected,
    deadline: Instant,
) -> io::Result<Reply> {
    transport::write(&mut stream, data, deadline)?;
    let reply = message::reply(
        token,
        read_frame(&mut stream, transport::MAX_REPLY, deadline)?,
    )?;
    if let Ok(value) = &reply {
        expected.validate(value).map_err(|_| invalid())?;
    }
    check(deadline)?;
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    use squeal_hooks::{Action, WaitId};
    use squeal_json::{Value, array, object};
    use std::io::Read;
    use std::net::Shutdown;
    use std::time::Duration;

    #[test]
    fn only_a_matching_success_confirms_cancellation() {
        let token = "ab".repeat(16);
        let id = format!("w{token}");
        let ack = object! {"hook" => array![1,"cancelled",&id]};
        let run = |value: Option<Value>| {
            let (client, mut peer) = UnixStream::pair().unwrap();
            client.set_nonblocking(true).unwrap();
            let end = Instant::now() + Duration::from_secs(1);
            if let Some(reply) = value {
                transport::write(&mut peer, &transport::frame(&reply, 512).unwrap(), end).unwrap();
            }
            peer.shutdown(Shutdown::Write).unwrap();
            let expected = Expected::Control(Action::Cancel(WaitId(id.clone())));
            let reply = exchange(client, &token, &[9], expected, end);
            let mut sent = vec![];
            peer.read_to_end(&mut sent).unwrap();
            assert_eq!(sent, [9]);
            reply
        };
        assert_eq!(run(None).unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
        for bad in [
            array![1, "ff".repeat(16), true, ack.clone()],
            array![
                1,
                &token,
                true,
                object! {"hook"=>array![1,"cancelled",format!("w{}", "ff".repeat(16))]}
            ],
            array![1, &token, true, object! {"hook"=>array![1,"ended",1]}],
            array![
                1,
                &token,
                true,
                object! {"hook"=>array![1,"cancelled",&id], "extra"=>0}
            ],
        ] {
            assert_eq!(
                run(Some(bad)).unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
        }
        assert_eq!(
            run(Some(array![1, &token, true, ack.clone()])).unwrap(),
            Ok(ack)
        );
    }
}
