//! Inputs are scoped to one check. The snapshot owner supplies stored evidence, not prose.
use super::{CheckId, Kind, Outcome, State, Validity};
use squeal_json::JsString;
use squeal_text::js;
pub use squeal_text::{
    retry_views::RetryReason,
    work::focused_views::{SourceLocation, TestFileFrame},
};
use std::collections::HashSet;

#[derive(Clone, Default)]
pub enum Origin {
    #[default]
    Own,
    Inherited {
        worktree: JsString,
        root: Option<JsString>,
        commit: Option<JsString>,
    },
    Imported {
        id: JsString,
        source: Option<JsString>,
        commit: Option<JsString>,
    },
}

/// The exact registered key's result, or the registration commit when there was none.
#[derive(Clone)]
pub enum BeforeEdits {
    Passed,
    Failed {
        worktree: JsString,
        root: Option<JsString>,
        commit: Option<JsString>,
    },
    Missing {
        commit: Option<JsString>,
    },
}

/// Registration-relative changes, excluding gaps. Start revisions go in `unknown`.
#[derive(Default)]
pub struct Changes {
    pub changed: HashSet<JsString>,
    pub unknown: HashSet<JsString>,
    pub sees_every_change: bool,
}

#[derive(Clone)]
pub struct Closure {
    pub paths: Vec<JsString>,
    /// None for this worktree. A peer's closure requires matching, non-null live keys.
    pub peer_key: Option<Option<String>>,
}

#[derive(Clone)]
pub struct Flaky {
    pub key: String,
    pub recovered: bool,
    pub no_earlier_pass: bool,
}

#[derive(Clone)]
pub struct PassedRetry {
    pub key: String,
    pub run: String,
    pub reason: RetryReason,
}

#[derive(Clone)]
pub struct Frame {
    /// First error of this check's failure at its recorded failure key.
    pub thrown: SourceLocation,
    pub caller: TestFileFrame,
}

#[derive(Clone)]
pub struct RecentResult {
    pub worktree: JsString,
    pub failed: bool,
    /// First error with a load, if any.
    pub load: Option<f64>,
}

#[derive(Clone, Default)]
pub struct Evidence {
    pub origin: Origin,
    pub location: Option<SourceLocation>,
    pub before: Option<BeforeEdits>,
    pub closure: Option<Closure>,
    pub frame: Option<Frame>,
    pub flaky: Option<Flaky>,
    pub retry: Option<PassedRetry>,
    pub current_key: Option<String>,
    pub result_key: Option<String>,
    /// Run stored for this check at its current key.
    pub current_run: Option<String>,
    /// Only global setup has no file key. Require separate proof of its live outcome.
    pub setup_current: bool,
    /// A global setup that failed here. What waits for it starts with an edit.
    pub waits_for_edit: bool,
    /// Newest first across all worktrees, as in listForCheck.
    pub recent: Vec<RecentResult>,
    pub worktree: JsString,
    /// The stored result has no matching proof: another version wrote it, or
    /// it is damaged. Or it is a fix whose file runs once more. Neither news
    /// nor an answer to earlier news until a run.
    pub unproved: bool,
    /// Seen in a run of a file that keeps no result: current at no key, ever.
    /// It says why, if that is known.
    pub unsaved: Option<String>,
    /// Runner recorded for this project in this worktree.
    pub runner: Option<String>,
}

#[derive(Default)]
pub struct Facts<'a> {
    pub before: Option<&'a BeforeEdits>,
    pub touched: Option<Vec<JsString>>,
    pub frame: Option<&'a TestFileFrame>,
    pub load: Option<f64>,
    pub flaky: Option<&'a Flaky>,
    pub retry: Option<RetryReason>,
}

impl State {
    pub fn effective_validity(&self, fresh: bool) -> Validity {
        let e = &self.evidence;
        let matched = match self.check {
            CheckId::Setup { .. } => e.setup_current,
            _ => e.current_key.is_some() && e.current_key == e.result_key,
        };
        match self.validity {
            Validity::Current if self.seen.outcome == Outcome::Unknown => Validity::Unknown,
            Validity::Current if !fresh || !matched => Validity::Stale,
            v => v,
        }
    }

    pub(super) fn attribute(
        &self,
        kind: Kind,
        from: Option<Outcome>,
        changes: Option<&Changes>,
        fresh: bool,
    ) -> Facts<'_> {
        let e = &self.evidence;
        let mut f = Facts::default();
        // The note is of two runs at one key. That holds for a result of this key
        // also where no engine confirms that it is the current one.
        let key = if fresh { &e.current_key } else { &e.result_key };
        if let Some(key) = key
            && let Some(note) = &e.flaky
            && note.key == *key
        {
            f.flaky = Some(note);
            if kind == Kind::FailToPass
                && let Some(retry) = &e.retry
                && retry.key == *key
                && e.current_run.as_ref() == Some(&retry.run)
            {
                f.retry = Some(retry.reason);
            }
        }
        if self.seen.outcome != Outcome::Fail {
            return f;
        }
        if kind == Kind::FirstSeenFail && from.is_none() {
            f.before = e.before.as_ref();
        }
        if let Some(frame) = &e.frame
            && e.location.as_ref() == Some(&frame.thrown)
            && !matches!(self.check, CheckId::Setup { .. })
            && frame.caller.path == *path(&self.check)
            && frame.thrown.path != frame.caller.path
        {
            f.frame = Some(&frame.caller);
        }
        if let Some(closure) = &e.closure
            && let Some(changes) = changes
        {
            f.touched = changes.touched(
                closure,
                fresh.then_some(&e.current_key).and_then(Option::as_ref),
            );
        }
        if self.summary.as_ref().is_some_and(timed_out) {
            let producer = match &e.origin {
                Origin::Own => e.worktree.clone(),
                Origin::Inherited { worktree, .. } => worktree.clone(),
                Origin::Imported { id, .. } => js!["import:", id],
            };
            f.load = e
                .recent
                .iter()
                .take(50)
                .find(|r| r.failed && r.worktree == producer)
                .and_then(|r| r.load);
        }
        f
    }
}

pub(super) fn path(c: &CheckId) -> &JsString {
    match c {
        CheckId::File { test_path, .. }
        | CheckId::Setup { test_path, .. }
        | CheckId::Test { test_path, .. } => test_path,
    }
}

// The reason grammar is ASCII. Use one byte per JS unit to find delimiters, then
// take names from the original units. Never compare a replacement character to a path.
fn syntax(s: &JsString) -> String {
    s.units()
        .map(|u| match u {
            0..=127 => u as u8 as char,
            0x2028 | 0x2029 => '\n',
            _ => '?',
        })
        .collect()
}

fn timed_out(s: &JsString) -> bool {
    let text = syntax(s);
    text.match_indices("timed out in ").any(|(i, prefix)| {
        let after = &text[i + prefix.len()..];
        let n = after.bytes().take_while(u8::is_ascii_digit).count();
        n > 0 && after[n..].starts_with("ms")
    })
}

impl Changes {
    fn touched(&self, closure: &Closure, key: Option<&String>) -> Option<Vec<JsString>> {
        if let Some(peer) = &closure.peer_key
            && (key.is_none() || peer.as_ref() != key)
        {
            return None;
        }
        if closure.paths.iter().any(|p| self.unknown.contains(p)) {
            return None;
        }
        let touched: Vec<_> = closure
            .paths
            .iter()
            .filter(|p| self.changed.contains(*p))
            .cloned()
            .collect();
        (!touched.is_empty() || self.sees_every_change).then_some(touched)
    }

    pub(super) fn own_edit(&self, state: &State) -> bool {
        if state.validity != Validity::Pending {
            return false;
        }
        let Some(reason) = &state.summary else {
            return false;
        };
        let text = syntax(reason);
        let Some(span) = moved_only(&text) else {
            return false;
        };
        let mut start = span.start;
        text[span].split(", ").all(|name| {
            let end = start + name.len();
            let path = reason.slice(start, end);
            start = end + 2;
            self.changed.contains(&path)
        })
    }
}

// Full-line match only. A second cause must not disappear behind an own edit.
fn moved_only(reason: &str) -> Option<std::ops::Range<usize>> {
    if reason.contains(['\n', '\r']) {
        return None;
    }
    let text = match reason.split_once(": ") {
        Some((runner, rest))
            if !runner.is_empty()
                && runner
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')) =>
        {
            rest
        }
        _ => reason,
    }
    .strip_prefix("vitest adapter: the run may have executed bytes no check key names, since ")?;
    for suffix in [
        " changed on disk after this run loaded it (task 001-146)",
        " changed on disk after this run loaded them (task 001-146)",
    ] {
        if let Some(names) = text.strip_suffix(suffix)
            && !names.is_empty()
        {
            let start = reason.len() - text.len();
            return Some(start..start + names.len());
        }
    }
    let (n, sample) =
        text.split_once(" files changed on disk after this run loaded them (task 001-146): ")?;
    let (shown, all) = sample.rsplit_once("; every path: ")?;
    (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && !shown.is_empty() && !all.is_empty())
        .then_some(reason.len() - all.len()..reason.len())
}
