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
    if !is_stream(&stream)?
        || !stream.local_addr()?.is_unnamed()
        || !stream.peer_addr()?.is_unnamed()
    {
        return Err(invalid());
    }
    stream.set_nonblocking(true)?;
    serve(&mut stream, end, |_body, _by| {
        let reply = message::response(token, Err(Refusal::Unavailable));
        Ok((transport::frame(&reply, transport::MAX_REPLY)?, None))
    })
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, net::Shutdown, time::Duration};

    const REQUEST: &[u8] = &[0, 0, 0, 1, 1];
    const OFFER: &[u8] = &[0, 0, 0, 1, 2];
    const VOTE: &[u8] = &[0, 0, 0, 1, 3];
    const ACK: &[u8] = &[0, 0, 0, 1, 4];

    #[test]
    fn held_operation_requires_one_complete_terminal_frame_and_eof() {
        for (vote, close) in [
            (VOTE.to_vec(), true),
            (vec![], true),
            (VOTE[..4].to_vec(), true),
            ([VOTE, VOTE].concat(), true),
            (VOTE.to_vec(), false),
        ] {
            let (mut client, mut child) = UnixStream::pair().unwrap();
            child.set_nonblocking(true).unwrap();
            let mut settled = false;
            client.write_all(REQUEST).unwrap();
            client.write_all(&vote).unwrap();
            if close {
                client.shutdown(Shutdown::Write).unwrap();
            }
            let by = Instant::now() + Duration::from_millis(if close { 1000 } else { 30 });
            let result = serve(&mut child, by, |body, end| {
                assert_eq!(body, &REQUEST[4..]);
                assert_eq!(end, by);
                Ok((
                    OFFER.to_vec(),
                    Some(Box::new(|vote, deadline| {
                        assert_eq!(vote, &VOTE[4..]);
                        assert_eq!(deadline, by);
                        settled = true;
                        Ok(ACK.to_vec())
                    })),
                ))
            });
            drop(child);
            let valid = close && vote == VOTE;
            assert_eq!(result.is_ok(), valid);
            assert_eq!(settled, valid);
            let end = Instant::now() + LIMIT;
            assert_eq!(
                transport::read_body(&mut client, 1, end).unwrap(),
                &OFFER[4..]
            );
            if valid {
                assert_eq!(
                    transport::read_body(&mut client, 1, end).unwrap(),
                    &ACK[4..]
                );
            }
        }
    }
}
