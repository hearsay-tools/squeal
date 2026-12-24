use super::{check, invalid, sys};
use squeal_json::Value;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Instant;

pub(super) const MAX_REQUEST: usize = 256 * 1024;
pub(crate) const MAX_REPLY: usize = 2 * 1024 * 1024;

pub(super) fn frame(value: &Value, max: usize) -> io::Result<Vec<u8>> {
    encode(None, value, max)
}

pub(super) fn command(tag: u8, value: &Value) -> io::Result<Vec<u8>> {
    encode(Some(tag), value, MAX_REQUEST)
}

fn encode(tag: Option<u8>, value: &Value, max: usize) -> io::Result<Vec<u8>> {
    let text = squeal_json::to_string(value);
    let len = text.len() + usize::from(tag.is_some());
    if len > max {
        return Err(invalid());
    }
    shape(text.as_bytes())?;
    let mut frame = Vec::with_capacity(len + 4);
    frame.extend_from_slice(&(len as u32).to_be_bytes());
    frame.extend(tag);
    frame.extend_from_slice(text.as_bytes());
    Ok(frame)
}

// Check depth and breadth before invoking the recursive parser. Require the
// compact D9 encoding so duplicate keys and rounded numbers cannot alias input.
fn shape(body: &[u8]) -> io::Result<()> {
    let mut quoted = false;
    let mut bytes = body.iter();
    let mut depth = 0usize;
    let mut items = 0;
    while let Some(&b) = bytes.next() {
        match b {
            b'"' => quoted = !quoted,
            b'\\' if quoted => {
                bytes.next();
            }
            b'[' | b'{' if !quoted => {
                depth += 1;
                items += 1;
            }
            b']' | b'}' if !quoted => depth = depth.saturating_sub(1),
            b',' if !quoted => items += 1,
            _ => {}
        }
        if depth > 32 || items > 65536 {
            return Err(invalid());
        }
    }
    Ok(())
}

pub(super) fn parse(body: &[u8]) -> io::Result<Value> {
    shape(body)?;
    let text = std::str::from_utf8(body).map_err(|_| invalid())?;
    let value = squeal_json::parse(text).map_err(|_| invalid())?;
    if squeal_json::to_string(&value) != text {
        return Err(invalid());
    }
    Ok(value)
}

pub(super) fn write(stream: &mut UnixStream, mut data: &[u8], end: Instant) -> io::Result<()> {
    while !data.is_empty() {
        check(end)?;
        match stream.write(data) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => data = &data[n..],
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                sys::poll(&mut [sys::interest(stream, libc::POLLOUT)], Some(end))?
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub(super) fn read_frame(stream: &mut UnixStream, max: usize, end: Instant) -> io::Result<Value> {
    let result = parse(&read_body(stream, max, end)?)?;
    check(end)?;
    Ok(result)
}

pub(super) fn read_body(stream: &mut UnixStream, max: usize, end: Instant) -> io::Result<Vec<u8>> {
    let mut read = |mut out: &mut [u8]| -> io::Result<()> {
        while !out.is_empty() {
            check(end)?;
            match stream.read(out) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => out = &mut out[n..],
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    sys::poll(&mut [sys::interest(stream, libc::POLLIN)], Some(end))?
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    };
    let mut header = [0; 4];
    read(&mut header)?;
    let len = u32::from_be_bytes(header) as usize;
    if len == 0 || len > max {
        return Err(invalid());
    }
    let mut body = vec![0; len];
    read(&mut body)?;
    Ok(body)
}
