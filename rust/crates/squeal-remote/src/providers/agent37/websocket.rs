//! RFC 6455 client framing for SSH. SHA-1 is required only for the public
//! handshake challenge (not for authentication, which belongs to TLS).
use super::net::random;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::io;

// RFC 3174 section 6.1, with explicit mod-2^32 additions.
fn sha1(input: &[u8]) -> [u8; 20] {
    let mut padded = input.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend((input.len() as u64 * 8).to_be_bytes());
    let mut h = [
        0x67452301u32,
        0xefcdab89,
        0x98badcfe,
        0x10325476,
        0xc3d2e1f0,
    ];
    for block in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for (word, bytes) in w.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_be_bytes(*bytes);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, x) in w.into_iter().enumerate() {
            let (f, k) = match i {
                0..20 => ((b & c) | (!b & d), 0x5a827999),
                20..40 => (b ^ c ^ d, 0x6ed9eba1),
                40..60 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6),
            };
            let t = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(x);
            [a, b, c, d, e] = [t, a, b.rotate_left(30), c, d];
        }
        for (sum, x) in h.iter_mut().zip([a, b, c, d, e]) {
            *sum = sum.wrapping_add(x);
        }
    }
    let mut digest = [0; 20];
    for (bytes, word) in digest.as_chunks_mut::<4>().0.iter_mut().zip(h) {
        bytes.copy_from_slice(&word.to_be_bytes());
    }
    digest
}
pub fn accept_of(key: &str) -> String {
    STANDARD.encode(sha1(
        format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes(),
    ))
}
pub(super) fn upgrade_request(host: &str, api_key: &str) -> io::Result<(String, String)> {
    let key = STANDARD.encode(random::<16>()?);
    let request = format!(
        "GET / HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: {key}\r\nX-Agent37-Key: {api_key}\r\n\r\n"
    );
    Ok((key, request))
}
/// None until the end of the headers. Preserve any frames read with the answer.
pub fn upgrade_answer<'a>(bytes: &'a [u8], key: &str) -> Result<Option<&'a [u8]>, String> {
    let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") else {
        return Ok(None);
    };
    let text = String::from_utf8_lossy(&bytes[..end]);
    let mut lines = text.split("\r\n");
    let mut status = lines.next().unwrap_or_default().split(' ');
    let code = match (status.next(), status.next()) {
        (Some("HTTP/1.0" | "HTTP/1.1"), Some(code))
            if code.len() == 3 && code.bytes().all(|b| b.is_ascii_digit()) =>
        {
            code
        }
        _ => return Err("not an HTTP response".into()),
    };
    if code != "101" {
        return Err(format!("HTTP {code}"));
    }
    let accept = lines.find_map(|s| {
        let (name, value) = s.split_once(':')?;
        name.eq_ignore_ascii_case("sec-websocket-accept")
            .then(|| value.trim())
    });
    if accept != Some(accept_of(key).as_str()) {
        return Err("the server's Sec-WebSocket-Accept does not match".into());
    }
    Ok(Some(&bytes[end + 4..]))
}

pub const BINARY: u8 = 2;
pub const CLOSE: u8 = 8;
pub const PING: u8 = 9;
pub const PONG: u8 = 10;
pub fn encode_frame(opcode: u8, payload: &[u8]) -> io::Result<Vec<u8>> {
    let n = payload.len();
    let mut bytes = Vec::with_capacity(n + 14);
    bytes.push(0x80 | opcode);
    match n {
        0..126 => bytes.push(0x80 | n as u8),
        126..65536 => {
            bytes.push(0xfe);
            bytes.extend((n as u16).to_be_bytes());
        }
        _ => {
            bytes.push(0xff);
            bytes.extend((n as u64).to_be_bytes());
        }
    }
    let mask = random::<4>()?;
    bytes.extend(mask);
    bytes.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    Ok(bytes)
}
pub struct Frame {
    pub fin: bool,
    pub opcode: u8,
    pub payload: Vec<u8>,
}
#[derive(Default)]
pub struct FrameDecoder {
    buffer: Vec<u8>,
    large: Option<Remaining>,
}
struct Remaining {
    bytes: usize,
    mask: [u8; 4],
    first: u8,
}
impl FrameDecoder {
    pub fn push(&mut self, chunk: &[u8]) -> Result<Vec<Frame>, &'static str> {
        self.decode(chunk, false)
    }
    /// SSH is a byte stream. Forward very large data frames in chunks rather
    /// than buffering an unbounded payload. Control frames remain atomic.
    pub(super) fn for_ssh(&mut self, chunk: &[u8]) -> Result<Vec<Frame>, &'static str> {
        self.decode(chunk, true)
    }
    fn decode(&mut self, chunk: &[u8], stream: bool) -> Result<Vec<Frame>, &'static str> {
        self.buffer.extend_from_slice(chunk);
        let mut frames = Vec::new();
        let mut data = &self.buffer[..];
        while !data.is_empty() {
            if let Some(part) = &mut self.large {
                let size = part.bytes.min(data.len());
                let payload = data[..size]
                    .iter()
                    .enumerate()
                    .map(|(i, b)| b ^ part.mask[i % 4])
                    .collect();
                part.bytes -= size;
                part.mask.rotate_left(size % 4);
                frames.push(Frame {
                    fin: part.bytes == 0 && part.first & 128 != 0,
                    opcode: part.first & 15,
                    payload,
                });
                if part.bytes == 0 {
                    self.large = None;
                }
                data = &data[size..];
                continue;
            }
            if data.len() < 2 {
                break;
            }
            let masked = data[1] & 128 != 0;
            let (len, header) = match data[1] & 127 {
                126 if data.len() >= 4 => (u16::from_be_bytes([data[2], data[3]]) as u64, 4),
                127 if data.len() >= 10 => {
                    (u64::from_be_bytes(data[2..10].try_into().unwrap()), 10)
                }
                126 | 127 => break,
                n => (n as u64, 2),
            };
            // Match Number.MAX_SAFE_INTEGER without allocating from the header.
            if len > (1 << 53) - 1 {
                return Err("a WebSocket frame too long");
            }
            let start = header + if masked { 4 } else { 0 };
            if data.len() < start {
                break;
            }
            if stream && len > 1 << 20 {
                if data[0] & 15 > BINARY {
                    return Err("a WebSocket frame too long");
                }
                let mask = if masked {
                    data[header..start].try_into().unwrap()
                } else {
                    [0; 4]
                };
                self.large = Some(Remaining {
                    bytes: len as usize,
                    mask,
                    first: data[0],
                });
                data = &data[start..];
                continue;
            }
            let end = start + len as usize;
            if data.len() < end {
                break;
            }
            let mut payload = data[start..end].to_vec();
            if masked {
                for (i, b) in payload.iter_mut().enumerate() {
                    *b ^= data[header + i % 4];
                }
            }
            frames.push(Frame {
                fin: data[0] & 128 != 0,
                opcode: data[0] & 15,
                payload,
            });
            data = &data[end..];
        }
        self.buffer.drain(..self.buffer.len() - data.len());
        Ok(frames)
    }
}
