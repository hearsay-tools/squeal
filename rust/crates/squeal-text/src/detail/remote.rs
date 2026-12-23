//! The remote's line and the unlisted line (`remoteLines`, `unlistedText` and the dormant
//! texts of `src/core/status/remote-status.ts`), and the containers' line (`containerLines`,
//! `container-status.ts`). The store reads beside them (`remoteOf`, `containersOf`) are
//! `squeal-sections`'.

use squeal_json::{JsString, Value};

use crate::decode::{Decoded, Fields, text};
use crate::detail::checks::{dormant_state, failed_runners};
use crate::detail::starts_with;
use crate::js;

/// `IDLE_RELEASED_PREFIX` (`runner-host/remote/summary.ts`).
pub const IDLE_RELEASED_PREFIX: &str = "remote machine released after ";

/// `DORMANT_REASON`.
pub const DORMANT_REASON: &str = "dormant (starts on first code edit or squeal run)";

/// `DORMANT_UNLISTED`.
pub const DORMANT_UNLISTED: &str =
    "tests not listed: remote dormant (starts on first code edit or squeal run)";

/// `leaseWaitUnlisted(pools)`.
pub fn lease_wait_unlisted(pools: &JsString) -> JsString {
    js![
        "tests not listed: remote dormant, waiting for a lease (",
        pools,
        "); they run once one is free"
    ]
}

/// `remoteLines(s)`: `Remote: <line>`, or the idle release's line as it is.
pub fn remote_lines(remote: Option<&JsString>) -> Vec<JsString> {
    match remote {
        None => Vec::new(),
        Some(line) if starts_with(line, IDLE_RELEASED_PREFIX) => vec![line.clone()],
        Some(line) => vec![js!["Remote: ", line]],
    }
}

/// `containerLines(s)`: `Containers: <line>` while the daemon keeps one.
pub fn container_lines(containers: Option<&JsString>) -> Vec<JsString> {
    containers
        .map(|line| vec![js!["Containers: ", line]])
        .unwrap_or_default()
}

/// `LEASE_WAIT`, `/^\S+ dormant: waiting for lease: (.*)$/` without flags, the pools: by code
/// unit, the first word ends at the first JavaScript whitespace, which must be a space, and `.`
/// takes no line terminator, so the pools run to the end of a one-line rest.
pub fn lease_wait_of(line: &JsString) -> Option<JsString> {
    let units: Vec<u16> = line.units().collect();
    let space =
        |u: u16| char::from_u32(u32::from(u)).is_some_and(squeal_keys::js::is_js_whitespace);
    let end = units.iter().position(|u| space(*u))?;
    if end == 0 || units[end] != u16::from(b' ') {
        return None;
    }
    let lead: Vec<u16> = "dormant: waiting for lease: ".encode_utf16().collect();
    let rest = units[end + 1..].strip_prefix(lead.as_slice())?;
    let terminator = |u: &u16| matches!(*u, 0x0a | 0x0d | 0x2028 | 0x2029);
    (!rest.iter().any(terminator)).then(|| JsString::from_utf16(rest.to_vec()))
}

/// The snapshot fields `unlistedText` reads.
#[derive(Debug, Clone, PartialEq)]
pub struct UnlistedView {
    pub listing_failed: Option<JsString>,
    pub failed_runners: Option<JsString>,
    pub remote_dormant: bool,
    pub remote: Option<JsString>,
}

impl UnlistedView {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(UnlistedView {
            listing_failed: f.opt("listingFailed", text)?,
            failed_runners: failed_runners(&f)?,
            remote_dormant: dormant_state(&f)?,
            remote: f.opt("remote", text)?,
        })
    }
}

/// `unlistedText(s, fallback)`: why the listing failed, that the remote is dormant (or waits for
/// a lease, read from the remote's line as `summaryFacts` reads it), or `fallback`.
pub fn unlisted_text(s: &UnlistedView, fallback: &JsString) -> JsString {
    if let Some(why) = &s.failed_runners {
        return js![
            "No test file is listed here: ",
            why,
            ". Squeal keeps trying, and at once after an edit."
        ];
    }
    match &s.listing_failed {
        Some(why) => js![
            "The daemon could not list this worktree's test files: ",
            why,
            ". It lists them again at the next revision."
        ],
        None if s.remote_dormant => match s.remote.as_ref().and_then(lease_wait_of) {
            None => DORMANT_UNLISTED.into(),
            Some(pools) => lease_wait_unlisted(&pools),
        },
        None => fallback.clone(),
    }
}
