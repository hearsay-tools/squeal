//! One owner for both directions of the TLS stream, including nested TLS.
//! Keep partial writes and poll the other direction during backpressure.
use super::{Opening, Outcome, TICK, pending};
use crate::providers::{
    agent37::websocket::{BINARY, CLOSE, FrameDecoder, PING, PONG, encode_frame},
    http::Stream,
    proxy::{LocalError, local},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use percent_encoding::percent_decode_str;
use std::{
    collections::VecDeque,
    io::{self, Read, Write},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Instant,
};

fn closed_by(opening: &Opening<'_>, payload: &[u8]) -> String {
    let [a, b, text @ ..] = payload else {
        return "server closed WebSocket (no status code)".into();
    };
    let code = u16::from_be_bytes([*a, *b]);
    let raw = String::from_utf8_lossy(text);
    let mut reason = String::new();
    let mut control = false;
    for c in raw.chars() {
        if !c.is_control() {
            reason.push(c)
        } else if !control {
            reason.push(' ')
        }
        control = c.is_control();
    }
    let reason = reason.trim();
    let sensitive = |s: &str| !s.is_empty() && (raw.contains(s) || reason.contains(s));
    let reflected = opening.proxy.as_ref().is_some_and(|url| {
        let pass = url.password().unwrap_or_default();
        let login = format!("{}:{pass}", url.username());
        let decoded = percent_decode_str(&login).decode_utf8_lossy();
        sensitive(url.username())
            || sensitive(&percent_decode_str(url.username()).decode_utf8_lossy())
            || sensitive(pass)
            || sensitive(&percent_decode_str(pass).decode_utf8_lossy())
            || sensitive(&STANDARD.encode(decoded.as_bytes()))
    });
    if reason.is_empty()
        || sensitive(opening.key)
        || reflected
        || ["bearer ", "basic ", "sk_", "x-agent37-key:"]
            .iter()
            .any(|needle| reason.to_ascii_lowercase().contains(needle))
    {
        return format!("server closed WebSocket (code {code})");
    }
    let reason = String::from_utf16_lossy(&reason.encode_utf16().take(120).collect::<Vec<_>>());
    format!("server closed WebSocket (code {code}: {})", reason.trim())
}

#[derive(Default)]
struct Bridge {
    to_peer: VecDeque<u8>,
    to_ssh: VecDeque<u8>,
    decoder: FrameDecoder,
    closing: Option<Instant>,
    peer_close: Option<String>,
}
impl Bridge {
    fn send(&mut self, opcode: u8, body: &[u8]) -> Result<(), LocalError> {
        self.to_peer.extend(encode_frame(opcode, body)?);
        Ok(())
    }
    fn receive(&mut self, o: &Opening<'_>, bytes: &[u8]) -> Result<(), LocalError> {
        for frame in self
            .decoder
            .for_ssh(bytes)
            .map_err(|_| local("an undecodable WebSocket frame"))?
        {
            match frame.opcode {
                CLOSE => {
                    if self.closing.is_none() {
                        self.send(CLOSE, &frame.payload[..frame.payload.len().min(2)])?;
                        self.closing = Some(Instant::now());
                        self.peer_close = Some(closed_by(o, &frame.payload));
                    } else {
                        self.peer_close = Some(String::new());
                    }
                    break;
                }
                PING if self.closing.is_none() => self.send(PONG, &frame.payload)?,
                0..=BINARY => self.to_ssh.extend(frame.payload),
                _ => (),
            }
        }
        Ok(())
    }
    fn note(self) -> Option<String> {
        self.peer_close.filter(|s| !s.is_empty())
    }
}
fn drain(out: &mut impl Write, buf: &mut VecDeque<u8>, progress: &mut bool) -> io::Result<bool> {
    if !buf.is_empty() {
        match out.write(buf.as_slices().0) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => {
                buf.drain(..n);
                *progress = true;
            }
            Err(e) if pending(&e) => return Ok(false),
            Err(e) => return Err(e),
        }
    }
    match out.flush() {
        Ok(()) => Ok(buf.is_empty()),
        Err(e) if pending(&e) => Ok(false),
        Err(e) => Err(e),
    }
}
pub(super) fn pump(
    o: &Opening<'_>,
    peer: &mut Stream,
    input: &mut impl Read,
    output: &mut impl Write,
    cancel: &AtomicBool,
    early: &[u8],
    rest: &[u8],
) -> Outcome {
    let mut bridge = Bridge::default();
    if !early.is_empty() {
        bridge.send(BINARY, early)?;
    }
    bridge.receive(o, rest)?;
    let mut buf = [0; 32768];
    while !cancel.load(Ordering::Acquire) {
        let mut progress = false;
        let Ok(local_ready) = drain(output, &mut bridge.to_ssh, &mut progress) else {
            return Ok(None);
        };
        let remote_ready = match drain(peer, &mut bridge.to_peer, &mut progress) {
            Ok(done) => done,
            Err(_) if bridge.closing.is_some() => return Ok(bridge.note()),
            Err(_) => return Ok(Some("connection closed by peer".into())),
        };
        if bridge
            .closing
            .is_some_and(|at| at.elapsed() >= o.options.close_timeout)
            || (bridge.peer_close.is_some() && local_ready && remote_ready)
        {
            return Ok(bridge.note());
        }
        if remote_ready && bridge.closing.is_none() {
            match input.read(&mut buf) {
                Err(e) if pending(&e) => (),
                Ok(0) | Err(_) => {
                    bridge.send(CLOSE, &1000u16.to_be_bytes())?;
                    bridge.closing = Some(Instant::now());
                    progress = true;
                }
                Ok(n) => {
                    bridge.send(BINARY, &buf[..n])?;
                    progress = true;
                }
            }
        }
        if local_ready && bridge.peer_close.is_none() && bridge.to_peer.len() < 1 << 20 {
            match peer.read(&mut buf) {
                Err(e) if pending(&e) => (),
                Ok(0) | Err(_) => {
                    return Ok(bridge
                        .closing
                        .is_none()
                        .then(|| "connection closed by peer".into()));
                }
                Ok(n) => {
                    bridge.receive(o, &buf[..n])?;
                    progress = true;
                }
            }
        }
        if !progress {
            thread::sleep(TICK);
        }
    }
    // Explicit shutdown never waits on the peer, even if it stopped reading.
    if bridge.closing.is_none() && bridge.to_peer.is_empty() {
        let _ = peer.write_all(&encode_frame(CLOSE, &1000u16.to_be_bytes())?);
        let _ = peer.flush();
    }
    Ok(None)
}
