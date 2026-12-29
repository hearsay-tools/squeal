//! RFC 1952 gzip encode/decode over `miniz_oxide` for `.json.gz` bundles.
mod bundle;
pub(crate) use bundle::read_proof_bundle;
pub use bundle::{parse_bundle, read_bundle, read_bundle_limited};
use miniz_oxide::{
    deflate::compress_to_vec,
    inflate::{
        TINFLStatus,
        core::{
            DecompressorOxide, decompress, inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF,
        },
    },
};

fn crc32(bytes: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut table = [0; 256];
        let mut i = 0;
        while i < 256 {
            let mut c = i as u32;
            let mut j = 0;
            while j < 8 {
                c = (c >> 1) ^ if c & 1 == 1 { 0xedb88320 } else { 0 };
                j += 1;
            }
            table[i] = c;
            i += 1;
        }
        table
    };
    !bytes.iter().fold(!0u32, |crc, &b| {
        TABLE[(crc as u8 ^ b) as usize] ^ (crc >> 8)
    })
}

pub fn gzip(data: &[u8]) -> Vec<u8> {
    let mut out = vec![31, 139, 8, 0, 0, 0, 0, 0, 0, 3];
    out.extend(compress_to_vec(data, 6));
    out.extend(crc32(data).to_le_bytes());
    out.extend((data.len() as u32).to_le_bytes());
    out
}

fn header(data: &[u8]) -> Option<usize> {
    if !data.starts_with(&[31, 139, 8]) || data.len() < 10 || data[3] & 0xe0 != 0 {
        return None;
    }
    let flags = data[3];
    let mut i = 10;
    if flags & 4 != 0 {
        i += 2 + usize::from(u16::from_le_bytes(data.get(i..i + 2)?.try_into().ok()?));
    }
    for flag in [8, 16] {
        if flags & flag != 0 {
            i += data.get(i..)?.iter().position(|&b| b == 0)? + 1;
        }
    }
    if flags & 2 != 0 {
        if data.get(i..i + 2)? != &crc32(&data[..i]).to_le_bytes()[..2] {
            return None;
        }
        i += 2;
    }
    Some(i)
}

/// Each member has its own deflate history and trailer. No padding or other
/// trailing bytes are allowed after the last complete member.
pub fn gunzip(bytes: &[u8]) -> Result<Vec<u8>, String> {
    decode_members(bytes, false)
}

const TOO_LARGE: &str = "gzip output exceeds limit";

/// As `gunzip`, but stop inflating once the combined members exceed `limit`.
/// A member's trailing ISIZE is neither trusted nor an upper bound.
pub fn gunzip_limited(bytes: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    decode_limited(bytes, false, limit)
}

fn decode_members(bytes: &[u8], allow_zero_terminator: bool) -> Result<Vec<u8>, String> {
    decode_limited(bytes, allow_zero_terminator, usize::MAX)
}

fn decode_limited(
    mut bytes: &[u8],
    allow_zero_terminator: bool,
    limit: usize,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut state = Box::<DecompressorOxide>::default();
    loop {
        let start = header(bytes).ok_or("invalid gzip header")?;
        let stream = bytes.get(start..).ok_or("truncated gzip header")?;
        let base = out.len();
        let rest = inflate_member(&mut state, stream, &mut out, limit)?;
        let (tail, next) = rest.split_at_checked(8).ok_or("truncated gzip trailer")?;
        let member = &out[base..];
        if (member.len() as u32).to_le_bytes() != tail[4..] {
            return Err("invalid gzip size".into());
        }
        if crc32(member).to_le_bytes() != tail[..4] {
            return Err("invalid gzip CRC32".into());
        }
        // For proof, Node's zlib.gunzipSync stops at the first zero at a member
        // boundary, regardless of what follows. Never trim before checking CRC32 and ISIZE.
        if next.is_empty() || (allow_zero_terminator && next.starts_with(&[0])) {
            return Ok(out);
        }
        bytes = next;
        state.init();
    }
}

fn inflate_member<'a>(
    state: &mut DecompressorOxide,
    mut stream: &'a [u8],
    out: &mut Vec<u8>,
    limit: usize,
) -> Result<&'a [u8], String> {
    let base = out.len();
    let mut pos = 0;
    loop {
        out.resize((base + pos + 32 * 1024).min(limit.saturating_add(1)), 0);
        let (status, used, written) = decompress(
            state,
            stream,
            &mut out[base..],
            pos,
            TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF,
        );
        stream = &stream[used..];
        pos += written;
        if base + pos > limit {
            return Err(TOO_LARGE.into());
        }
        match status {
            TINFLStatus::Done => {
                out.truncate(base + pos);
                return Ok(stream);
            }
            TINFLStatus::HasMoreOutput if written > 0 => (),
            _ => return Err("invalid gzip stream".into()),
        }
    }
}

#[test]
fn output_limit_spans_members_and_allows_exact_boundary() {
    let mut bytes = gzip(&[42; 65536]);
    bytes.extend(gzip(b"end"));
    assert_eq!(gunzip_limited(&bytes, 65539).unwrap().len(), 65539);
    for limit in [0, 32768, 65536, 65538] {
        assert_eq!(
            gunzip_limited(&bytes, limit).unwrap_err(),
            "gzip output exceeds limit"
        );
    }
}
