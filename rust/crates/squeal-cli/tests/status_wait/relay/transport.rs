//! The CLI waits for a greeting. A ping then closes without a request.
use super::{Log, Pass, Rule};
use squeal_json::{Value, parse};
use std::{
    io::{self, Read, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    path::Path,
    thread,
    time::Instant,
};

/// Only EOF before the first byte can be a ping. A partial header or
/// payload, including WouldBlock, is a transport failure.
fn read_frame(stream: &mut UnixStream) -> io::Result<Option<Vec<u8>>> {
    let mut frame = vec![0; 4];
    if stream.read(&mut frame[..1])? == 0 {
        return Ok(None);
    }
    stream.read_exact(&mut frame[1..])?;
    let len = u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize;
    if len == 0 {
        return Err(io::Error::other("empty frame"));
    }
    frame.resize(4 + len, 0);
    stream.read_exact(&mut frame[4..])?;
    Ok(Some(frame))
}

fn upstream(stream: &mut UnixStream) -> io::Result<Vec<u8>> {
    read_frame(stream)?.ok_or_else(|| io::ErrorKind::UnexpectedEof.into())
}

fn moved(reply: &[u8]) -> io::Result<Vec<u8>> {
    let invalid = || io::Error::other("not a successful checkpoint with pending");
    let Value::Array(mut fields) =
        parse(&String::from_utf8_lossy(&reply[4..])).map_err(|_| invalid())?
    else {
        return Err(invalid());
    };
    let [_, _, Value::Bool(true), Value::Object(cut)] = fields.as_mut_slice() else {
        return Err(invalid());
    };
    let pending = cut
        .get("pending")
        .and_then(Value::as_bool)
        .ok_or_else(invalid)?;
    cut.insert("pending", !pending);
    let text = Value::Array(fields).to_string();
    let mut out = (text.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(text.as_bytes());
    Ok(out)
}

pub(super) fn relay(
    mut client: UnixStream,
    real: &Path,
    started: Instant,
    rule: &Rule,
    log: &Log,
    pass: &Pass,
) -> io::Result<()> {
    // Force BSD-style inheritance even on Linux, then restore blocking
    // before cloning. Only the listener should poll.
    log.record("inherit nonblocking", client.set_nonblocking(true))?;
    log.record("blocking client", client.set_nonblocking(false))?;
    let mut up = log.record("connect", UnixStream::connect(real))?;
    let mut up_read = log.record("clone upstream", up.try_clone())?;
    let mut client_write = log.record("clone client", client.try_clone())?;
    let (mark, marked) = std::sync::mpsc::channel::<(usize, bool)>();
    thread::scope(|scope| {
        scope.spawn(move || {
            let _ = respond(&mut up_read, &mut client_write, log, marked, started);
            let _ = client_write.shutdown(Shutdown::Write);
        });
        if let Ok(Some(frame)) = log.record("request", read_frame(&mut client)) {
            let seen = log.request(&frame, started, rule, pass);
            if log.record("forward request", up.write_all(&frame)).is_ok() {
                log.calls.lock().unwrap()[seen.0].forwarded = true;
                let _ = mark.send(seen);
            }
        }
        drop(mark);
        // Keep the request side open until the client leaves: an early EOF
        // could read as a cancelled call.
        let _ = log.record("client EOF", io::copy(&mut client, &mut io::sink()));
        let _ = up.shutdown(Shutdown::Write);
    });
    Ok(())
}

fn respond(
    up_read: &mut UnixStream,
    client_write: &mut UnixStream,
    log: &Log,
    marked: std::sync::mpsc::Receiver<(usize, bool)>,
    started: Instant,
) -> io::Result<()> {
    let hello = log.record("greeting", upstream(up_read))?;
    log.record("write greeting", client_write.write_all(&hello))?;
    let Ok((index, flip)) = marked.recv() else {
        return Ok(());
    };
    let Some(reply) = log.record("reply", read_frame(up_read))? else {
        if log.calls.lock().unwrap()[index].expired() {
            return Ok(());
        }
        return log.record("early reply EOF", Err(io::ErrorKind::UnexpectedEof.into()));
    };
    let reply = if flip {
        log.record("move proof", moved(&reply))?
    } else {
        reply
    };
    {
        let call = &mut log.calls.lock().unwrap()[index];
        call.reply = String::from_utf8_lossy(&reply[4..]).into_owned();
        call.took = Some(started.elapsed() - call.at);
    }
    if let Err(e) = client_write.write_all(&reply) {
        if e.kind() == io::ErrorKind::BrokenPipe && log.calls.lock().unwrap()[index].expired() {
            return Ok(());
        }
        return log.record("write reply", Err(e));
    }
    let call = &mut log.calls.lock().unwrap()[index];
    call.written = true;
    call.moved = flip;
    Ok(())
}

#[test]
fn a_partial_header_is_not_a_ping() {
    let (mut client, mut relay) = UnixStream::pair().unwrap();
    client.write_all(&[0, 0]).unwrap();
    client.shutdown(Shutdown::Write).unwrap();
    assert_eq!(
        read_frame(&mut relay).unwrap_err().kind(),
        io::ErrorKind::UnexpectedEof
    );
    assert!(read_frame(&mut relay).unwrap().is_none());
}
