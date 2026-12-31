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
        Some(line) if lease_wait_of(line).is_some() => vec![js![
            "Remote: ",
            line,
            "; Squeal looks again by itself, at an unreachable pool once a minute"
        ]],
        Some(line) => vec![js!["Remote: ", line]],
    }
}

/// The summary names the lane's own next try (`remote_summary_line`), so the machine is away.
pub fn remote_lost(line: &JsString) -> bool {
    line.to_string_lossy()
        .contains("; Squeal tries again by itself from ")
}

/// The state of the summary, before its reason: no lane reached the machine, and none was refused.
pub fn unreachable(line: &str) -> bool {
    let state = line.split(['(', ';']).next().unwrap_or_default();
    state.trim_end().ends_with(": unreachable")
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

/// Why no pool was free, from the line of a stack that does not wait for one.
fn no_pool_free_unlisted(line: &JsString) -> Option<JsString> {
    const UNTIL: &str = "not run until the next code edit or squeal run";
    let line = line.to_string_lossy();
    let (_, rest) = line.split_once(" dormant: no pool free (")?;
    let (why, _) = rest.rsplit_once(&format!("); {UNTIL}"))?;
    Some(format!("tests not listed: no pool free ({why}); {UNTIL}").into())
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
/// a lease, read from the remote's line as `summaryFacts` reads it), or `fallback`. Unlike
/// TypeScript, it also says why a walk found no pool (032-1091).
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
        None if s.remote_dormant => {
            let read = |of: fn(&JsString) -> Option<JsString>| s.remote.as_ref().and_then(of);
            read(|line| lease_wait_of(line).map(|pools| lease_wait_unlisted(&pools)))
                .or_else(|| read(no_pool_free_unlisted))
                .unwrap_or_else(|| DORMANT_UNLISTED.into())
        }
        None => fallback.clone(),
    }
}

#[test]
fn an_unlisted_worktree_says_why_no_pool_was_free() {
    let said = |line: &str| {
        let view = UnlistedView {
            listing_failed: None,
            failed_runners: None,
            remote_dormant: true,
            remote: Some(line.into()),
        };
        let text = unlisted_text(&view, &"nothing".into());
        text.to_string_lossy().into_owned()
    };
    let line = "stack dormant: no pool free (a unreachable (x (y); z)); not run until the next code edit or squeal run (whenFull \"not-run\")";
    assert_eq!(
        said(line),
        "tests not listed: no pool free (a unreachable (x (y); z)); not run until the next code edit or squeal run"
    );
    let starts = "stack dormant: starts on first code edit or squeal run (a)";
    assert_eq!(said(starts), DORMANT_UNLISTED);
}

#[test]
fn a_lost_machine_is_one_that_its_lane_tries_again() {
    let line = "pool a: ssh a: unreachable (x); Squeal tries again by itself from 2026-11-24T12:00:00.000Z; edit runs of node-test";
    assert!(remote_lost(&line.into()));
    assert!(!remote_lost(&"pool a: ssh a: awake".into()));
    assert!(unreachable(line) && unreachable("ssh a: unreachable"));
    for line in [
        "ssh a: refused (disk of b: unreachable (x)); edit runs of vitest",
        "stack dormant: waiting for lease: a unreachable (x)",
        "ssh a: awake; edit runs of vitest",
    ] {
        assert!(!unreachable(line), "{line}");
    }
}

#[test]
fn a_wait_for_a_pool_says_that_nobody_has_to_ask_again() {
    let said = |line: &str| {
        remote_lines(Some(&line.into()))[0]
            .to_string_lossy()
            .into_owned()
    };
    let line = "stack dormant: waiting for lease: a unreachable (x)";
    assert_eq!(
        said(line),
        format!(
            "Remote: {line}; Squeal looks again by itself, at an unreachable pool once a minute"
        )
    );
    let line = "pool a: ssh a: awake";
    assert_eq!(said(line), format!("Remote: {line}"));
}
