//! A private child serves one operation, never a project.
use super::{LIMIT, check, eof, invalid, sys, transport, valid_token};
use crate::{
    VERSION,
    scratch::Scratch,
    service::private,
    socket::{
        Refusal, Request,
        native::{self, Operation},
    },
};
use std::{
    ffi::OsString,
    io,
    os::{
        fd::{AsFd, AsRawFd},
        unix::net::UnixStream,
    },
    path::Path,
    time::Instant,
};

/// Dedicated dev process only. The inherited socket is stdin, never stdout.
pub fn inherited(args: &[OsString]) -> io::Result<()> {
    let end = Instant::now() + LIMIT;
    let (scratch, token, mut stream) = bootstrap(args)?;
    serve(&mut stream, &scratch, token, end, |request, by| {
        private::dispatch(&scratch, token, request, by)
    })
}

pub(super) fn bootstrap(args: &[OsString]) -> io::Result<(Scratch, &str, UnixStream)> {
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
    let stream = UnixStream::from(io::stdin().as_fd().try_clone_to_owned()?);
    if !is_stream(&stream)?
        || !stream.local_addr()?.is_unnamed()
        || !stream.peer_addr()?.is_unnamed()
    {
        return Err(invalid());
    }
    stream.set_nonblocking(true)?;
    Ok((scratch, token, stream))
}

// A connected Unix datagram pair also has two unnamed addresses. It cannot
// preserve this protocol's byte stream across a short header or body read.
#[allow(unsafe_code)]
fn is_stream(stream: &UnixStream) -> io::Result<bool> {
    let mut kind: libc::c_int = 0;
    let mut len = size_of_val(&kind) as libc::socklen_t;
    // SAFETY: SO_TYPE writes one int to this live buffer of the supplied size.
    let result = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_TYPE,
            std::ptr::addr_of_mut!(kind).cast(),
            &mut len,
        )
    };
    if result < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(kind == libc::SOCK_STREAM)
}

fn serve(
    stream: &mut UnixStream,
    scratch: &Scratch,
    token: &str,
    end: Instant,
    operation: impl FnOnce(&Request, Instant) -> Result<(Vec<u8>, Option<private::Offer>), Refusal>,
) -> io::Result<()> {
    let body = transport::read_body(stream, transport::MAX_REQUEST, end)?;
    let (request, expiry) = native::decode_request(scratch, token, &body)?;
    if matches!(
        request,
        Request::Native {
            op: Operation::PrivateVerdict,
            ..
        }
    ) {
        return Err(invalid());
    }
    let mut by = end.min(expiry);
    check(by)?;
    let result = if matches!(&request, Request::Native { op, hook, .. } if op.private_slow(hook)) {
        let peer = std::sync::Arc::new(stream.try_clone()?);
        let result = private::wait(scratch, token, &request, &mut by, move |until| {
            // EOF or any input before a terminal answer cancels the wait.
            let mut fds = [sys::interest(&*peer, libc::POLLIN)];
            sys::poll(&mut fds, Some(until)).is_ok() && fds[0].revents == 0
        });
        by = by.min(Instant::now() + LIMIT);
        result
    } else {
        operation(&request, by)
    };
    let (reply, held) = match result {
        Ok(result) => result,
        Err(reason) => (native::encode_reply(token, &request, Err(reason))?, None),
    };
    respond(stream, scratch, token, by, &request, reply, held)
}

pub(super) fn respond(
    stream: &mut UnixStream,
    scratch: &Scratch,
    token: &str,
    by: Instant,
    request: &Request,
    reply: Vec<u8>,
    held: Option<private::Offer>,
) -> io::Result<()> {
    transport::write(stream, &reply, by)?;
    if let Some(offer) = held {
        let vote = transport::read_body(stream, transport::MAX_REQUEST, by)?;
        let (vote, expiry) = native::decode_request(scratch, token, &vote)?;
        let by = by.min(expiry);
        // Extra bytes, a second Prepare, a missing EOF or a lost caller
        // abandon the book. Never resume before the last byte is proven.
        eof(stream, by)?;
        check(by)?;
        let outcome = offer
            .verdict(scratch, request, &vote, by)
            .map_err(|_| invalid())?;
        let ack = native::encode_reply(token, &vote, Ok(outcome))?;
        transport::write(stream, &ack, by)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/pair/admission.rs"]
mod tests;
