//! The private child never launches or serves a project. No stateful handler
//! until native request and exact verdict validation are joined here.
use super::{LIMIT, check, eof, frame, invalid, transport, valid_token};
use crate::{
    VERSION,
    scratch::Scratch,
    socket::{Refusal, message},
};
use std::{
    ffi::OsString,
    io,
    os::{fd::AsFd, unix::net::UnixStream},
    path::Path,
    time::Instant,
};

/// Dedicated dev process only. The inherited socket is stdin, never stdout.
pub fn inherited(args: &[OsString]) -> io::Result<()> {
    let end = Instant::now() + LIMIT;
    let [anchor, clone, token, version] = args else {
        return Err(invalid());
    };
    let token = token
        .to_str()
        .filter(|s| valid_token(s))
        .ok_or_else(invalid)?;
    if version != VERSION || anchor.len() > 4096 {
        return Err(invalid());
    }
    let scratch = Scratch::open(Path::new(anchor))?;
    if clone != scratch.clone_id() {
        return Err(invalid());
    }
    let mut stream = UnixStream::from(io::stdin().as_fd().try_clone_to_owned()?);
    if !stream.local_addr()?.is_unnamed() || !stream.peer_addr()?.is_unnamed() {
        return Err(invalid());
    }
    stream.set_nonblocking(true)?;
    serve(&mut stream, end, |_body, _by| {
        let reply = message::response(token, Err(Refusal::Unavailable));
        Ok((transport::frame(&reply, transport::MAX_REPLY)?, None))
    })
}

// Only a held terminal reply supplies this callback. It owns the original
// suspended book, checks the exact verdict and never re-resolves a target.
type Verdict<'a> = Box<dyn FnOnce(&[u8], Instant) -> io::Result<Vec<u8>> + 'a>;

fn serve<'a>(
    stream: &mut UnixStream,
    end: Instant,
    operation: impl FnOnce(&[u8], Instant) -> io::Result<(Vec<u8>, Option<Verdict<'a>>)>,
) -> io::Result<()> {
    let body = transport::read_body(stream, transport::MAX_REQUEST, end)?;
    check(end)?;
    let (reply, held) = operation(&body, end)?;
    frame(&reply, transport::MAX_REPLY)?;
    transport::write(stream, &reply, end)?;
    if let Some(verdict) = held {
        let vote = transport::read_body(stream, transport::MAX_REQUEST, end)?;
        eof(stream, end)?;
        check(end)?;
        let ack = verdict(&vote, end)?;
        frame(&ack, transport::MAX_REPLY)?;
        transport::write(stream, &ack, end)?;
    }
    Ok(())
}
