use super::message::Expected;
use super::transport::read_frame;
use super::{
    Lifecycle, Pong, Refusal, Reply, Request, Scratch, VERSION, check, invalid, message, sys,
    transport,
};
use std::io;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Instant;

/// 032-597: another installation's daemon answered. Its version is known, so a
/// caller can name it, and a stop can speak to it (`ping_any`).
#[derive(Debug)]
pub struct OtherVersion(pub Pong);
impl std::fmt::Display for OtherVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let theirs = &self.0.version;
        write!(
            f,
            "the daemon of this clone is Squeal {theirs}, not {VERSION}: run `squeal stop` in each worktree of the clone and end the sessions that use {theirs}, then `squeal start`"
        )
    }
}
impl std::error::Error for OtherVersion {}
impl OtherVersion {
    pub fn of(e: &io::Error) -> Option<&Self> {
        e.get_ref()?.downcast_ref()
    }
}

/// A greeting has no place for text of any length: it ends up in messages.
fn version(text: &str) -> bool {
    (1..=64).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-+".contains(&b))
}

/// The greeting of a daemon of any version.
fn open(scratch: &Scratch, deadline: Instant) -> io::Result<(UnixStream, Pong)> {
    open_or(scratch, deadline, None)
}

/// 032-902: what a caller asks once at `at` about the process that has not
/// greeted by then. Its error ends the wait. Else the wait goes on, on the same
/// connection, so a daemon that is only slow is heard as before.
pub(crate) struct Ungreeted<'a> {
    pub at: Instant,
    pub ask: &'a dyn Fn(u32) -> Option<io::Error>,
}

fn open_or(
    scratch: &Scratch,
    deadline: Instant,
    ungreeted: Option<&Ungreeted>,
) -> io::Result<(UnixStream, Pong)> {
    check(deadline)?;
    let path = scratch.socket().map_err(io::Error::other)?;
    greeted(&path, scratch.clone_id(), deadline, ungreeted)
}

fn greeted(
    path: &Path,
    clone: &str,
    deadline: Instant,
    ungreeted: Option<&Ungreeted>,
) -> io::Result<(UnixStream, Pong)> {
    check(deadline)?;
    let mut stream = sys::connect(path)?;
    if let Some(Ungreeted { at, ask }) = ungreeted {
        let mut fds = [sys::interest(&stream, libc::POLLIN)];
        sys::poll(&mut fds, Some(deadline.min(*at)))?;
        if fds[0].revents == 0
            && let Some(error) = sys::listener(&stream).and_then(ask)
        {
            return Err(error);
        }
    }
    let hello = read_frame(&mut stream, 512, deadline)?;
    let Some([v, theirs, id, incarnation, lifecycle]) = hello.as_array().map(Vec::as_slice) else {
        return Err(invalid());
    };
    let token = incarnation.as_str().ok_or_else(invalid)?;
    let theirs = theirs.as_str().filter(|v| version(v)).ok_or_else(invalid)?;
    if *v != 1 || id.as_str() != Some(clone) || !crate::primitives::valid_token(token) {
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
            version: theirs.into(),
            clone_id: clone.into(),
            incarnation: token.into(),
            lifecycle,
        },
    ))
}

/// Returns a validated greeting only. Timeout and malformed replies are not absence.
/// A daemon of another version is an error that names it.
pub fn ping(scratch: &Scratch, deadline: Instant) -> io::Result<Pong> {
    ping_or(scratch, deadline, None)
}

pub(crate) fn ping_or(
    scratch: &Scratch,
    deadline: Instant,
    ungreeted: Option<&Ungreeted>,
) -> io::Result<Pong> {
    let (_, pong) = open_or(scratch, deadline, ungreeted)?;
    if pong.version != VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            OtherVersion(pong),
        ));
    }
    Ok(pong)
}

/// Whether a process listens on this clone's socket, also one that has no time
/// to greet: the socket file of a dead one refuses. A full queue is a live one.
pub fn listens(scratch: &Scratch) -> bool {
    scratch
        .socket()
        .is_ok_and(|path| match sys::connect(&path) {
            Ok(_) => true,
            Err(e) => e.kind() == io::ErrorKind::WouldBlock,
        })
}

/// `ping` for a stop, which also ends what another version serves here.
pub fn ping_any(scratch: &Scratch, deadline: Instant) -> io::Result<Pong> {
    open(scratch, deadline).map(|(_, pong)| pong)
}

/// 032-1224: asks `pid`, the daemon of the deleted clone `common`, to end now
/// instead of at its next look. The clone cannot name its socket any more, so
/// the caller does. What it answers tells nothing: its store is gone.
pub fn shutdown_deleted(
    socket: &Path,
    common: &Path,
    pid: u32,
    deadline: Instant,
) -> io::Result<()> {
    let clone = common.to_str().ok_or(io::ErrorKind::InvalidInput)?;
    let clone = squeal_store::layout::clone_id_of(clone);
    let (stream, owner) = greeted(socket, &clone, deadline, None)?;
    // A new clone at the path can have its own daemon by now.
    if sys::listener(&stream).is_some_and(|peer| peer != pid) {
        return Err(invalid());
    }
    if owner.lifecycle == Lifecycle::Stopping {
        return Ok(());
    }
    let request = Request::Shutdown;
    let data = request.packet_to(&owner.version, &clone, &owner.incarnation, deadline)?;
    let expected = Expected::for_request(&request);
    exchange(stream, &owner.incarnation, &data, expected, deadline).map(drop)
}

/// A validated server refusal is distinct from transport loss (outcome unknown).
/// Another version is asked only for what a stop needs, in its own version.
pub fn call(
    scratch: &Scratch,
    owner: &Pong,
    request: &Request,
    deadline: Instant,
) -> io::Result<Reply> {
    call_on_line(scratch, owner, request, deadline).map(|(reply, _)| reply)
}

/// The connection of an answered poll. A daemon keeps its end open while there
/// can be no news for the wait, and closes it when there can. One that ends, or
/// that does not know of this, closes it too.
pub(crate) struct Line(UnixStream);

impl Line {
    /// Whether the other end is closed. Sleeps until it is, or `until`.
    pub(crate) fn closed(&self, until: Instant) -> bool {
        let mut line = [sys::interest(&self.0, libc::POLLIN)];
        sys::poll(&mut line, Some(until)).is_err() || line[0].revents != 0
    }
}

/// `call`, and the connection it came on.
pub(crate) fn call_on_line(
    scratch: &Scratch,
    owner: &Pong,
    request: &Request,
    deadline: Instant,
) -> io::Result<(Reply, Option<Line>)> {
    check(deadline)?;
    if owner.version != VERSION
        && !matches!(
            request,
            Request::Stats | Request::Unregister { .. } | Request::Shutdown
        )
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let data = request
        .packet_to(
            &owner.version,
            scratch.clone_id(),
            &owner.incarnation,
            deadline,
        )
        .map_err(|e| {
            if e.kind() == io::ErrorKind::InvalidData {
                io::ErrorKind::InvalidInput.into()
            } else {
                e
            }
        })?;
    exchanged(scratch, owner, &data, request, deadline)
}

/// 032 D16: what a Starting daemon answered SessionStart's intent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intended {
    /// Bounded intent kept by this incarnation. Not a registration, watch,
    /// consumer or delivery.
    Accepted,
    /// Accepted while preparing the old store. Still no consumer.
    Preparing,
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
        Ok(v) if v == squeal_json::object! {"intent" => "preparing"} => Ok(Intended::Preparing),
        Ok(v) if v == squeal_json::object! {"intent" => "ready"} => Ok(Intended::Ready),
        Ok(_) => return Err(invalid()),
        Err(why) => Err(why),
    })
}

fn exchanged(
    scratch: &Scratch,
    owner: &Pong,
    data: &[u8],
    request: &Request,
    deadline: Instant,
) -> io::Result<(Reply, Option<Line>)> {
    let (mut stream, current) = open(scratch, deadline)?;
    if current.incarnation != owner.incarnation
        || current.version != owner.version
        || current.clone_id != owner.clone_id
    {
        return Err(invalid());
    }
    let asks = match current.lifecycle {
        Lifecycle::Ready => true,
        // A stop ends a start that waits for a store (032-592).
        Lifecycle::Starting => matches!(request, Request::Abandon) || request.shell_end().is_some(),
        Lifecycle::Stopping => false,
    };
    if !asks {
        return Ok((Err(Refusal::Unavailable), None));
    }
    let expected = Expected::for_request(request);
    let token = &current.incarnation;
    let reply = exchange_on(&mut stream, token, data, expected, deadline)?;
    Ok((reply, Some(Line(stream))))
}

pub(super) fn exchange(
    mut stream: UnixStream,
    token: &str,
    data: &[u8],
    expected: Expected,
    deadline: Instant,
) -> io::Result<Reply> {
    exchange_on(&mut stream, token, data, expected, deadline)
}

fn exchange_on(
    stream: &mut UnixStream,
    token: &str,
    data: &[u8],
    expected: Expected,
    deadline: Instant,
) -> io::Result<Reply> {
    transport::write(stream, data, deadline)?;
    let reply = message::reply(
        token,
        read_frame(stream, transport::MAX_REPLY, deadline)?,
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
