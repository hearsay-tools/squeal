//! Scratch identities. Wire tokens are canonical lowercase, while Git also
//! accepts uppercase hex for object names.
use std::io::{self, Read};

pub(crate) fn random_bytes() -> io::Result<[u8; 16]> {
    let mut bytes = [0; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes)
}

pub(crate) fn random_hex() -> io::Result<String> {
    Ok(squeal_keys::digest::hex(&random_bytes()?))
}

/// Canonical hex spelling of a fixed-width field in a daemon message.
pub fn lower_hex(s: &str, width: usize) -> bool {
    s.len() == width && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub(crate) fn valid_token(s: &str) -> bool {
    lower_hex(s, 32)
}

pub(crate) fn valid_generation(s: &str) -> bool {
    s.strip_prefix('g').is_some_and(valid_token)
}

pub(crate) fn lower_oid(oid: &str) -> bool {
    git_oid(oid.as_bytes()) && !oid.bytes().any(|b| b.is_ascii_uppercase())
}

pub(crate) fn git_oid(oid: &[u8]) -> bool {
    matches!(oid.len(), 40 | 64) && oid.iter().all(u8::is_ascii_hexdigit)
}
