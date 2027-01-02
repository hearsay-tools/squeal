//! The CLI waits for a greeting. A ping then closes without a request.
use super::{Asked, Instead, Log, Pass, REFRESH, Rule, STATS, Told};
use squeal_json::{Value, object, parse};
use std::{
    io::{self, Read, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    path::Path,
    sync::atomic::Ordering,
    thread,
    time::{Duration, Instant},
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

/// Pass an answer that tells the queue or an observation to `told`; any other stays as it is.
fn told_queue(reply: Vec<u8>, told: &Told) -> Vec<u8> {
    let Ok(Value::Array(mut fields)) = parse(&String::from_utf8_lossy(&reply[4..])) else {
        return reply;
    };
    match fields.get_mut(3) {
        Some(Value::Object(cut))
            if ["queue", "withdrawals", "observation"]
                .iter()
                .any(|key| cut.get(key).is_some()) =>
        {
            told(cut)
        }
        _ => return reply,
    }
    framed(&Value::Array(fields).to_string())
}

fn instead(index: usize, log: &Log, asked: &Asked) -> Option<Instead> {
    let calls = log.calls.lock().unwrap()[..=index].to_vec();
    asked(&calls[index], &calls[..index])
}

/// The question for held files under a name of the same length that no
/// daemon knows, so the real one answers as an older one does.
fn unheard(mut frame: Vec<u8>) -> Vec<u8> {
    let (known, unknown) = (br#"["holding","#, br#"["unknown","#);
    if let Some(at) = frame.windows(known.len()).position(|w| w == known) {
        frame[at..at + known.len()].copy_from_slice(unknown);
    }
    frame
}

/// A look that names files and waits for them, as one that does not wait.
fn unraised(frame: Vec<u8>) -> Vec<u8> {
    let Some(body) = (frame[4] == REFRESH)
        .then(|| frame[5..].strip_suffix(b"\"],true]]"))
        .flatten()
    else {
        return frame;
    };
    let body = [&[REFRESH], body, b"\"],false]]"].concat();
    let mut out = (body.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(&body);
    out
}

/// The daemon gets a read in the question's place, which does nothing: stats.
/// It takes no parameters, so it fits in the place of any question. One that
/// does not fit loses its answer, and the client sees a lost call and no refusal.
fn only_read(frame: &[u8]) -> io::Result<Vec<u8>> {
    let invalid = || io::Error::other("not a request");
    let Value::Array(mut fields) =
        parse(&String::from_utf8_lossy(&frame[5..])).map_err(|_| invalid())?
    else {
        return Err(invalid());
    };
    *fields.last_mut().ok_or_else(invalid)? = Value::Null;
    let body = Value::Array(fields).to_string();
    let mut out = ((body.len() + 1) as u32).to_be_bytes().to_vec();
    out.push(STATS);
    out.extend_from_slice(body.as_bytes());
    Ok(out)
}

fn answered(reply: &[u8], answer: Instead) -> io::Result<Vec<u8>> {
    let Ok(Value::Array(mut fields)) = parse(&String::from_utf8_lossy(&reply[4..])) else {
        return Err(io::Error::other("not a reply"));
    };
    fields.truncate(2);
    fields.extend(match answer {
        Instead::Lose | Instead::Hold(_) => return Err(io::Error::other("no answer to give")),
        Instead::Take => [Value::Bool(true), object! {}],
        Instead::Refuse(why) => [Value::Bool(false), Value::Int(why as i64)],
    });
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
    // Of the named files the key has moved, of all others the count.
    if let Some(Value::Array(files)) = cut.get("files").cloned() {
        let mut files = files;
        let Some(Value::Object(file)) = files.first_mut() else {
            return Err(io::Error::other("no named file"));
        };
        file.insert("key", "moved");
        cut.insert("files", files);
    } else {
        let pending = cut
            .get("pending")
            .and_then(Value::as_bool)
            .ok_or_else(invalid)?;
        cut.insert("pending", !pending);
    }
    Ok(framed(&Value::Array(fields).to_string()))
}

pub(super) fn relay(
    mut client: UnixStream,
    real: &Path,
    started: Instant,
    (rule, told, asked): (&Rule, &Told, &Asked),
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
    let (mark, marked) = std::sync::mpsc::channel::<(usize, bool, Option<Instead>)>();
    thread::scope(|scope| {
        scope.spawn(move || {
            let _ = respond(&mut up_read, &mut client_write, log, marked, started, told);
            let _ = client_write.shutdown(Shutdown::Write);
        });
        if let Ok(Some(mut frame)) = log.record("request", request(&mut client)) {
            if log.older.load(Ordering::Acquire) {
                frame = unheard(frame);
            }
            let (index, flip) = log.request(&frame, started, rule, pass);
            if log.unraised.load(Ordering::Acquire) {
                frame = unraised(frame);
            }
            let answer = instead(index, log, asked);
            let sent = match answer {
                Some(Instead::Refuse(_) | Instead::Take) => {
                    only_read(&frame).and_then(|f| up.write_all(&f))
                }
                Some(Instead::Lose | Instead::Hold(_)) | None => up.write_all(&frame),
            };
            // The daemon hangs up on a connection that brings no request for 2 s
            // (`socket/desk.rs`), and a rule may hold one longer.
            let held = started.elapsed() - log.calls.lock().unwrap()[index].at;
            let late = |e: &io::Error| left(e) && held >= Duration::from_secs(2);
            let sent = match sent {
                Err(e) if late(&e) => Err(e),
                sent => log.record("forward request", sent),
            };
            if sent.is_ok() {
                log.calls.lock().unwrap()[index].forwarded = true;
                let _ = mark.send((index, flip, answer));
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
    marked: std::sync::mpsc::Receiver<(usize, bool, Option<Instead>)>,
    started: Instant,
    told: &Told,
) -> io::Result<()> {
    let hello = log.record("greeting", upstream(up_read))?;
    match client_write.write_all(&hello) {
        Err(e) if left(&e) => return Ok(()),
        written => log.record("write greeting", written)?,
    }
    let Ok((index, flip, answer)) = marked.recv() else {
        return Ok(());
    };
    let Some(reply) = log.record("reply", read_frame(up_read))? else {
        if log.calls.lock().unwrap()[index].expired() {
            return Ok(());
        }
        return log.record("early reply EOF", Err(io::ErrorKind::UnexpectedEof.into()));
    };
    if let Some(Instead::Lose) = answer {
        return Ok(());
    }
    let answer = match answer {
        Some(Instead::Hold(time)) => {
            std::thread::sleep(time);
            None
        }
        answer => answer,
    };
    let reply = match answer {
        Some(answer) => log.record("answer", answered(&reply, answer))?,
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
    log.around(index, true);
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
