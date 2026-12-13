//! One private Slow observer crossing to one Ready incarnation (032-183/193).
//!
//! 1. Trusted matching binaries only. Bind the canonical event inputs **before**
//!    192 issues the two secrets. Include clone/build, literal settings and root,
//!    hook, identity, policy, generation, durable turn, expiry and all of 190's
//!    Evidence (boot/dev/ino, origin_ns, epoch_ms and started_ms).
//!    Never take progress, keys, or the binding from the CLI.
//! 2. At first contact start one Window before sending a or waiting for the
//!    Main writer. Charge transit and use the same end for both calls. Freeze
//!    unfinished progress (including freeze_ns, handoff proof and Git) once.
//!    Send a and D. Recompute the binding, check authority and consume a via
//!    192. Only a **confirmed commit** supplies H(b) for Challenges::retain.
//! 3. Echo (N,D) directly to the pinned child. Only a matching echo releases
//!    (N,b,P). On loss, ambiguity, death or cancellation discard, never retry.
//!    A leaked opening after rollback can cost capacity, but lacks b. This
//!    depends on intact scratch and private direct transport, not signatures,
//!    memory erasure or protection from hostile same-uid code/interception.
//! 4. Bound each complete frame separately (256 KiB including envelope).
//!    Finish once. Verify clocks, actual turn, policy, handoff and pins under the new
//!    owner before admission. Reobserve and win cancellation before dispatch.
//!    Transcript equality alone proves neither eligibility nor a live result.

#![cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "032-193: remove when private observer dispatch joins"
    )
)]

use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

const MAX_BYTES: usize = 256 * 1024;
const MAX_PENDING: usize = 32;

type Bytes = [u8; 32];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Binding(Bytes);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Opening(pub(crate) Bytes);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Nonce(pub(crate) Bytes);

pub(crate) struct Echo {
    pub(crate) nonce: Nonce,
    pub(crate) opening: Opening,
}

// v1: SHA-256 over consecutive (u32 big-endian byte length, literal bytes)
// frames, including the domain. No text conversion, sorting or concatenation.
fn digest(fields: &[&[u8]]) -> Option<Bytes> {
    let mut hash = Sha256::new();
    for &field in fields {
        if field.is_empty() || field.len() > MAX_BYTES {
            return None;
        }
        hash.update(u32::try_from(field.len()).ok()?.to_be_bytes());
        hash.update(field);
    }
    Some(hash.finalize().into())
}

impl Binding {
    /// A single canonical encoding with its own unambiguous field boundaries.
    pub(crate) fn new(canonical: &[u8]) -> Option<Self> {
        digest(&[b"squeal-dev/observer/binding/v1", canonical]).map(Self)
    }

    pub(crate) fn bytes(self) -> Bytes {
        self.0
    }
}

fn server_id(server: &str) -> Option<Bytes> {
    let bytes: Bytes = server.as_bytes().try_into().ok()?;
    bytes
        .iter()
        .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        .then_some(bytes)
}

fn transcript(binding: Binding, server: &Bytes, progress: &[u8]) -> Option<Opening> {
    digest(&[
        b"squeal-dev/observer/opening/v1",
        &binding.bytes(),
        server,
        progress,
    ])
    .map(Opening)
}

#[derive(Clone, Copy)]
pub(crate) struct Window {
    start: Instant,
    end: Instant,
}

impl Window {
    /// Both instants on the trusted local timeline. Never restart at commit.
    pub(crate) fn new(start: Instant, expiry: Instant) -> Option<Self> {
        let end = expiry.min(start.checked_add(Duration::from_secs(2))?);
        let window = Self { start, end };
        window.live(Instant::now()).then_some(window)
    }

    pub(crate) fn deadline(self) -> Instant {
        self.end
    }

    fn live(self, now: Instant) -> bool {
        self.start <= now && now < self.end
    }
}

/// The observer retains this immutable borrow until the single echo check.
pub(crate) struct Frozen<'a> {
    opening: Opening,
    server: Bytes,
    progress: &'a [u8],
    secret: Bytes,
    window: Window,
}

pub(crate) struct Finish<'a> {
    pub(crate) nonce: Nonce,
    pub(crate) secret: Bytes,
    pub(crate) progress: &'a [u8],
}

impl<'a> Frozen<'a> {
    pub(crate) fn new(
        binding: Binding,
        server: &str,
        progress: &'a [u8],
        secret: Bytes,
        window: Window,
    ) -> Option<Self> {
        let server = server_id(server)?;
        let opening = transcript(binding, &server, progress)?;
        window.live(Instant::now()).then_some(Self {
            opening,
            server,
            progress,
            secret,
            window,
        })
    }

    pub(crate) fn opening(&self) -> Opening {
        self.opening
    }

    pub(crate) fn answer(self, server: &str, echo: Echo) -> Option<Finish<'a>> {
        if self.server != server_id(server)?
            || self.opening != echo.opening
            || !self.window.live(Instant::now())
        {
            return None;
        }
        Some(Finish {
            nonce: echo.nonce,
            secret: self.secret,
            progress: self.progress,
        })
    }
}

struct Pending<T> {
    retained: T,
    binding: Binding,
    opening: Opening,
    commitment: Bytes,
    window: Window,
}

/// One per Ready service. Drop on shutdown. No durable or successor lookup.
pub(crate) struct Challenges<T = ()> {
    server: Bytes,
    pending: Mutex<HashMap<Nonce, Pending<T>>>,
}

impl<T> Challenges<T> {
    pub(crate) fn new(server: &str) -> Option<Self> {
        Some(Self {
            server: server_id(server)?,
            pending: Mutex::default(),
        })
    }

    /// `commitment` is 192's confirmed SHA-256(b), never a client field.
    /// Reject active collisions. After take or expiry we rely on that durable
    /// burn and fresh OS randomness, not a growing set of used nonces.
    pub(crate) fn retain(
        &self,
        binding: Binding,
        opening: Opening,
        commitment: Bytes,
        window: Window,
        retained: T,
    ) -> Option<Echo> {
        let mut bytes = [0; 32];
        File::open("/dev/urandom")
            .ok()?
            .read_exact(&mut bytes)
            .ok()?;
        self.insert(
            Nonce(bytes),
            Pending {
                retained,
                binding,
                opening,
                commitment,
                window,
            },
        )
    }

    fn insert(&self, nonce: Nonce, entry: Pending<T>) -> Option<Echo> {
        let mut pending = self.pending.lock().ok()?;
        let now = Instant::now();
        pending.retain(|_, p| now < p.window.deadline());
        if !entry.window.live(now)
            || pending.len() >= MAX_PENDING
            || pending.contains_key(&nonce)
            || pending.values().any(|p| p.commitment == entry.commitment)
        {
            return None;
        }
        let opening = entry.opening;
        pending.insert(nonce, entry);
        Some(Echo { nonce, opening })
    }

    pub(crate) fn cancel(&self, nonce: Nonce) -> bool {
        self.take(nonce).is_some()
    }

    fn take(&self, nonce: Nonce) -> Option<Pending<T>> {
        self.pending.lock().ok()?.remove(&nonce)
    }

    pub(crate) fn matches_server(&self, server: &str) -> bool {
        server_id(server) == Some(self.server)
    }

    /// Take before checking any finish material. Never give the caller a
    /// choice of binding or retained state, even on a failed verification.
    pub(crate) fn redeem<'a>(
        &self,
        server: &str,
        nonce: Nonce,
        secret: &[u8],
        progress: &'a [u8],
    ) -> Option<(T, Verified<'a>)> {
        let pending = self.take(nonce)?;
        let binding = pending.binding;
        if !self.matches_server(server)
            || secret.len() != 32
            || pending.commitment != Bytes::from(Sha256::digest(secret))
            || pending.opening != transcript(binding, &self.server, progress)?
            || !pending.window.live(Instant::now())
        {
            return None;
        }
        Some((
            pending.retained,
            Verified {
                binding,
                progress,
                end: pending.window.deadline(),
            },
        ))
    }
}

/// Only the exact bytes that passed the one-shot challenge can be decoded.
pub(crate) struct Verified<'a> {
    binding: Binding,
    progress: &'a [u8],
    end: Instant,
}

impl<'a> Verified<'a> {
    pub(crate) fn for_binding(self, binding: Binding) -> Option<(&'a [u8], Instant)> {
        (binding == self.binding).then_some((self.progress, self.end))
    }
}
