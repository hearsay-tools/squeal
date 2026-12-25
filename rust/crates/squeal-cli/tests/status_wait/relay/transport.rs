//! The CLI waits for a greeting. A ping then closes without a request.
use super::{Instead, Log, MOVE_UP, Moves, Pass, Rule, Told};
use squeal_daemon::socket::Refusal;
use squeal_json::{Value, parse};
use std::{
    io::{self, Read, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    path::Path,
    thread,
    time::Instant,
};

/// A client that gives up closes with the greeting unread, which resets us.
fn left(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::ConnectionReset | io::ErrorKind::BrokenPipe
    )
}

/// Like EOF, a client that left before its first byte made no request.
fn request(client: &mut UnixStream) -> io::Result<Option<Vec<u8>>> {
    let mut first = [0];
    match client.read(&mut first) {
        Ok(0) => Ok(None),
        Err(e) if left(&e) => Ok(None),
        Ok(_) => rest(client, first[0]).map(Some),
        Err(e) => Err(e),
    }
}

/// Only EOF before the first byte can be a ping. A partial header or
/// payload, including WouldBlock, is a transport failure.
fn read_frame(stream: &mut UnixStream) -> io::Result<Option<Vec<u8>>> {
    let mut first = [0];
    if stream.read(&mut first)? == 0 {
        return Ok(None);
    }
    rest(stream, first[0]).map(Some)
}

fn rest(stream: &mut UnixStream, first: u8) -> io::Result<Vec<u8>> {
    let mut frame = vec![first, 0, 0, 0];
    stream.read_exact(&mut frame[1..])?;
    let len = u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize;
    if len == 0 {
        return Err(io::Error::other("empty frame"));
    }
    frame.resize(4 + len, 0);
    stream.read_exact(&mut frame[4..])?;
    Ok(frame)
}

fn upstream(stream: &mut UnixStream) -> io::Result<Vec<u8>> {
    read_frame(stream)?.ok_or_else(|| io::ErrorKind::UnexpectedEof.into())
}

/// Pass an answer that tells the queue to `told`; any other stays as it is.
fn told_queue(reply: Vec<u8>, told: &Told) -> Vec<u8> {
    let Ok(Value::Array(mut fields)) = parse(&String::from_utf8_lossy(&reply[4..])) else {
        return reply;
    };
    match fields.get_mut(3) {
        Some(Value::Object(cut)) if cut.get("queue").is_some() => told(cut),
        _ => return reply,
    }
    framed(&Value::Array(fields).to_string())
}

/// The daemon gets the question at a revision it has left: it takes it and
/// moves nothing. The CLI gets that answer, or a refusal in its place.
fn instead(frame: Vec<u8>, index: usize, log: &Log, moves: &Moves) -> (Vec<u8>, Option<Refusal>) {
    let (before, revision) = {
        let calls = log.calls.lock().unwrap();
        let Some(revision) = calls[index].moves_up() else {
            return (frame, None);
        };
        let before = calls[..index].iter().filter(|c| c.moves_up().is_some());
        (before.count(), revision)
    };
    let refusal = match moves(revision, before) {
        None => return (frame, None),
        Some(Instead::Take) => None,
        Some(Instead::Refuse(why)) => Some(why),
    };
    let body = String::from_utf8(frame[5..].to_vec()).unwrap();
    let left = body.replace(&format!("{MOVE_UP}{revision},"), &format!("{MOVE_UP}0,"));
    let mut out = ((left.len() + 1) as u32).to_be_bytes().to_vec();
    out.push(frame[4]);
    out.extend_from_slice(left.as_bytes());
    (out, refusal)
}

fn refused(reply: &[u8], why: Refusal) -> io::Result<Vec<u8>> {
    let Ok(Value::Array(mut fields)) = parse(&String::from_utf8_lossy(&reply[4..])) else {
        return Err(io::Error::other("not a reply"));
    };
    fields.truncate(2);
    fields.extend([Value::Bool(false), Value::Int(why as i64)]);
    Ok(framed(&Value::Array(fields).to_string()))
}

fn framed(text: &str) -> Vec<u8> {
    let mut out = (text.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(text.as_bytes());
    out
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
    Ok(framed(&Value::Array(fields).to_string()))
}

pub(super) fn relay(
    mut client: UnixStream,
    real: &Path,
    started: Instant,
    (rule, told, moves): (&Rule, &Told, &Moves),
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
    let (mark, marked) = std::sync::mpsc::channel::<(usize, bool, Option<Refusal>)>();
    thread::scope(|scope| {
        scope.spawn(move || {
            let _ = respond(&mut up_read, &mut client_write, log, marked, started, told);
            let _ = client_write.shutdown(Shutdown::Write);
        });
        if let Ok(Some(frame)) = log.record("request", request(&mut client)) {
            let (index, flip) = log.request(&frame, started, rule, pass);
            let (frame, refusal) = instead(frame, index, log, moves);
            if log.record("forward request", up.write_all(&frame)).is_ok() {
                log.calls.lock().unwrap()[index].forwarded = true;
                let _ = mark.send((index, flip, refusal));
            }
        }
        drop(mark);
        // Keep the request side open until the client leaves: an early EOF
        // could read as a cancelled call.
        match io::copy(&mut client, &mut io::sink()) {
            Err(e) if !left(&e) => drop(log.record::<()>("client EOF", Err(e))),
            _ => {}
        }
        let _ = up.shutdown(Shutdown::Write);
    });
    Ok(())
}

fn respond(
    up_read: &mut UnixStream,
    client_write: &mut UnixStream,
    log: &Log,
    marked: std::sync::mpsc::Receiver<(usize, bool, Option<Refusal>)>,
    started: Instant,
    told: &Told,
) -> io::Result<()> {
    let hello = log.record("greeting", upstream(up_read))?;
    match client_write.write_all(&hello) {
        Err(e) if left(&e) => return Ok(()),
        written => log.record("write greeting", written)?,
    }
    let Ok((index, flip, refusal)) = marked.recv() else {
        return Ok(());
    };
    let Some(reply) = log.record("reply", read_frame(up_read))? else {
        if log.calls.lock().unwrap()[index].expired() {
            return Ok(());
        }
        return log.record("early reply EOF", Err(io::ErrorKind::UnexpectedEof.into()));
    };
    let reply = match refusal {
        Some(why) => log.record("refuse", refused(&reply, why))?,
        None => told_queue(reply, told),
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

#[test]
fn a_client_that_leaves_with_the_greeting_unread_made_no_request() {
    let (client, mut relay) = UnixStream::pair().unwrap();
    relay.write_all(b"greeting").unwrap();
    drop(client);
    assert!(request(&mut relay).unwrap().is_none());

    let (mut client, mut relay) = UnixStream::pair().unwrap();
    relay.write_all(b"greeting").unwrap();
    client.write_all(&[0, 0]).unwrap();
    drop(client);
    assert!(
        request(&mut relay).is_err(),
        "a partial request is a failure"
    );
}
