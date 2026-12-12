//! `src/core/status/feed-late.ts`: the one sentence for what the counts leave out, edits not
//! read while the change feed is late, the revision's test files not listed, or both.

use squeal_json::JsString;

use crate::daemon::Daemon;
use crate::js;
use crate::js::num;
use crate::work::views::WorkSnapshot;
use crate::zone::utc_time_text;

/// `runnersHave(runners, start)`: `Vitest has`, `Vitest and pytest have`, `the test runner has`.
pub fn runners_have(runners: Option<&[JsString]>, start: bool) -> JsString {
    let runners = runners.unwrap_or_default();
    let Some((last, rest)) = runners.split_last() else {
        return if start {
            "The test runner has".into()
        } else {
            "the test runner has".into()
        };
    };
    if rest.is_empty() {
        return js![last, " has"];
    }
    js![js::join(rest, ", "), " and ", last, " have"]
}

/// `unlistedText({ revision, runners })` with its default `files`: the sentence, with a period.
pub fn unlisted_text(revision: f64, runners: Option<&[JsString]>) -> JsString {
    js![
        runners_have(runners, true),
        " not yet listed the test files of revision ",
        num(revision),
        ", so new test files are not counted."
    ]
}

/// `readWaitText(command)`.
pub fn read_wait_text(command: &JsString) -> JsString {
    js![
        "`",
        command,
        " status --wait 60000 <path>...` asks it to read them and waits for the files your paths select."
    ]
}

/// `lateText(late, revision, command)`.
pub fn late_text(since: f64, revision: f64, command: &JsString) -> JsString {
    js![
        "Squeal has not yet read edits made after ",
        utc_time_text(since),
        "; these results cover revision ",
        num(revision),
        " and earlier. ",
        read_wait_text(command)
    ]
}

/// `behindText(late, revision, command, runners)`: both delays in one sentence.
fn behind_text(
    since: f64,
    revision: f64,
    command: &JsString,
    runners: Option<&[JsString]>,
) -> JsString {
    js![
        "Squeal is behind: it has not read edits made after ",
        utc_time_text(since),
        ", and ",
        runners_have(runners, false),
        " not listed revision ",
        num(revision),
        "'s test files yet, so new test files are not counted. ",
        read_wait_text(command)
    ]
}

/// The header fields the delay sentence reads (`DelayFields`).
#[derive(Debug, Clone, Copy)]
pub struct DelayFields<'a> {
    pub revision: f64,
    pub runner_part_pending: Option<bool>,
    pub listing_runners: Option<&'a [JsString]>,
}

/// `delaysText(header, late, command)`: `late` is the late feed's `since`.
pub fn delays_text(
    header: DelayFields<'_>,
    late: Option<f64>,
    command: &JsString,
) -> Option<JsString> {
    let pending = header.runner_part_pending == Some(true);
    match late {
        None => pending.then(|| unlisted_text(header.revision, header.listing_runners)),
        Some(since) if pending => Some(behind_text(
            since,
            header.revision,
            command,
            header.listing_runners,
        )),
        Some(since) => Some(late_text(since, header.revision, command)),
    }
}

/// `lateOf(daemon)`: the feed's lag while the daemon is alive.
pub fn late_of(daemon: Option<&Daemon>) -> Option<f64> {
    match daemon {
        Some(Daemon::Alive(a)) => a.late,
        _ => None,
    }
}

/// `delaysLines(s, command)`: status's line after the revision line, when there is a delay.
pub fn delays_lines(s: &WorkSnapshot, command: &JsString) -> Vec<JsString> {
    let header = DelayFields {
        revision: s.revision,
        runner_part_pending: s.runner_part_pending,
        listing_runners: s.listing_runners.as_deref(),
    };
    delays_text(header, late_of(Some(&s.daemon)), command)
        .into_iter()
        .collect()
}
