//! `formatStatus` (`src/core/status/format-status.ts`): text `squeal status` from the snapshot,
//! decoded once into `squeal-text`'s views ([`TextView`]), then each renderer in TypeScript's
//! order. The renderers are rows 032-17, 032-19 and 032-21's; this module only orders them and
//! ports the few lines `formatStatus` builds itself: the known failures, `Affected checks:`,
//! the owed checkpoint, the excluded Vitest projects and files, and `More:`.

use squeal_json::{JsString, Object, Value};
use squeal_text::check::{CheckId, format_check};
use squeal_text::daemon::InvalidTime;
use squeal_text::decode::{DecodeError, Decoded, Fields, text};
use squeal_text::detail::block::{Collate, detail_lines, hidden_parts};
use squeal_text::detail::checks::{
    Validity, counted_text, earlier_failures_lines, failure_count_text, known_failure_counts,
    not_current_text, split_by_validity,
};
use squeal_text::detail::code::{code_status_lines, coverage_status_lines};
use squeal_text::detail::commit::commit_lines;
use squeal_text::detail::config::{config_problems_line, ignored_config_lines};
use squeal_text::detail::full_suite::full_suite_text;
use squeal_text::detail::identity::status_revision_text;
use squeal_text::detail::imports::import_default_lines;
use squeal_text::detail::lint::lint_status_part;
use squeal_text::detail::remote::{container_lines, remote_lines, remote_lost, unlisted_text};
use squeal_text::detail::shared::{node_mismatch_lines, squeal_mismatch_lines};
use squeal_text::group::group_tier_lines;
use squeal_text::js::{js_min, num};
use squeal_text::retry::{RECORDED_UNKNOWN_TEXT, RetryCommandWords, recorded_text, unsaved_text};
use squeal_text::slow::{slow_affected_text, slow_tier_text};
use squeal_text::words::{excluded_files_text, excluded_projects_text, plural};
use squeal_text::work::feed_late::delays_lines;
use squeal_text::work::focused::focused_lines;
use squeal_text::work::header::no_results_text;
use squeal_text::work::holds::hold_lines;
use squeal_text::work::next_step_text::from_base;
use squeal_text::work::outstanding::{OutstandingOptions, outstanding_lines};
use squeal_text::work::phase_files::phase_lines;
use squeal_text::work::slot_holders::slow_slot_lines;
use squeal_text::work::test_frame::at_text;
use squeal_text::zone::Zone;

use crate::text_view::{Breakdown, KnownFailure, TextView};

/// `StatusFormatOptions` and what `formatStatus` takes beside the snapshot.
pub struct FormatOptions<'a> {
    pub now: f64,
    /// How the text names the CLI (`statusCommand`).
    pub command: &'a JsString,
    pub full: bool,
    pub all_notes: bool,
    /// `baseOf(root, cwd)`: `None` reads as the root.
    pub base: Option<&'a JsString>,
    /// A wait's last read found no daemon record while a daemon held the lock.
    pub locked: bool,
    /// This runtime's version (`squealVersion()`), for `ignoredConfigLines`.
    pub own: &'a JsString,
    pub zone: &'a dyn Zone,
    pub collate: &'a dyn Collate,
}

/// Why the text could not be built: a snapshot field of a type TypeScript's types exclude, or a
/// time `toISOString` throws on (`RangeError: Invalid time value`).
#[derive(Debug)]
pub enum FormatError {
    Decode(DecodeError),
    InvalidTime,
}

impl From<DecodeError> for FormatError {
    fn from(error: DecodeError) -> Self {
        FormatError::Decode(error)
    }
}

impl From<InvalidTime> for FormatError {
    fn from(_: InvalidTime) -> Self {
        FormatError::InvalidTime
    }
}

/// `formatStatus(result, now, command, options)`.
pub fn format_status(result: &Object, o: &FormatOptions<'_>) -> Result<JsString, FormatError> {
    let value = Value::Object(result.clone());
    if result.get("available").and_then(Value::as_bool) != Some(true) {
        return Ok(format_unavailable(&value, o)?);
    }
    let v = TextView::decode(&value, "result")?;
    let full = o.all_notes || o.full;
    let cmd = o.command;
    let w = &v.work;
    let mut lines: Vec<JsString> = vec![squeal_text::js![
        "Revision: ",
        status_revision_text(&v.identity)
    ]];
    lines.extend(hold_lines(w.holds.as_deref(), cmd, o.zone));
    lines.extend(delays_lines(w, cmd));
    let unlisted = w.test_files_listed == Some(false);
    if unlisted {
        lines.push(unlisted_text(&v.unlisted, &no_results_text(cmd)));
    }
    if !(unlisted && v.known_failures.is_empty()) {
        let current: Vec<_> = split_by_validity(&v.known_failures, |f| f.validity)
            .current
            .into_iter()
            .map(|f| f.check)
            .collect();
        lines.push(squeal_text::js![
            "Known failures: ",
            failure_count_text(&current),
            not_current_text(&v.not_current)
        ]);
    }
    let validities: Vec<_> = v.known_failures.iter().map(|f| f.validity).collect();
    lines.extend(
        earlier_failures_lines(known_failure_counts(&validities))
            .into_iter()
            .map(JsString::from),
    );
    for f in &v.known_failures {
        failure_lines(f, &v.worktree_id, o, &mut lines);
    }
    lines.extend(focused_lines(w, full, o.zone));
    if !unlisted {
        lines.push(squeal_text::js!["Affected checks: ", affected(&v, cmd)]);
    }
    if v.not_current.unconfirmed > 0.0 {
        let what = unconfirmed_text(v.not_current.unconfirmed);
        lines.push(format!("Not confirmed yet: {what}").into());
    }
    lines.push(squeal_text::js![
        "Full-suite checkpoint: ",
        full_suite_text(&v.full_suite, cmd)
    ]);
    lines.extend(remote_lines(v.remote.as_ref()));
    lines.extend(container_lines(v.containers.as_ref()));
    lines.extend(import_default_lines(&v.imports));
    lines.extend(node_mismatch_lines(v.shared.as_ref(), cmd));
    lines.extend(squeal_mismatch_lines(v.shared.as_ref(), full));
    lines.extend(owed_line(&v));
    lines.extend(slow_tier_text(&v.tier, cmd, o.zone));
    lines.extend(group_tier_lines(&v.tier, cmd, None, o.zone));
    lines.extend(commit_lines(v.detail.commit_line.as_ref(), full));
    lines.extend(slow_slot_lines(w));
    lines.extend(phase_lines(w));
    let options = OutstandingOptions {
        all: full,
        base: o.base.cloned(),
        locked: o.locked,
        remote_lost: v.remote.as_ref().is_some_and(remote_lost),
    };
    lines.extend(outstanding_lines(w, o.now, cmd, &options, o.zone)?);
    lines.extend(code_status_lines(v.code.as_ref(), cmd));
    lines.extend(coverage_status_lines(v.code.as_ref(), cmd));
    lines.extend(lint_status_part(v.lint.as_ref(), cmd));
    lines.extend(config_problems_line(&v.config, cmd));
    lines.extend(ignored_config_lines(&v.config, cmd, o.own));
    lines.extend(excluded_lines(&v));
    if full {
        lines.push(JsString::new());
        lines.extend(detail_lines(&v.detail, o.now, cmd, o.all_notes, o.collate)?);
    } else {
        let parts = hidden_parts(&v.detail, cmd, o.collate)?;
        lines.push(squeal_text::js![
            "More: `",
            cmd,
            " status --full` adds ",
            list_text(&parts)
        ]);
    }
    Ok(squeal_text::js![squeal_text::js::join(&lines, "\n"), "\n"])
}

/// A known failure's lines: the check, its summary, where and when, and its recorded facts.
fn failure_lines(
    f: &KnownFailure,
    here: &JsString,
    o: &FormatOptions<'_>,
    out: &mut Vec<JsString>,
) {
    out.push(squeal_text::js!["  FAIL  ", format_check(&f.check)]);
    if !f.summary.is_empty() {
        out.push(squeal_text::js!["        ", f.summary]);
    }
    let mut at: Vec<JsString> = Vec::new();
    if let Some(location) = &f.location {
        at.push(at_text(location, f.test_file_frame.as_ref()));
    }
    if f.unsaved {
        at.push(unsaved_text(f.observed_at).into());
    } else {
        at.push(format!("observed at revision {}", num(f.observed_at)).into());
        at.push(validity_name(f.validity).into());
    }
    out.push(squeal_text::js![
        "        ",
        squeal_text::js::join(&at, ", ")
    ]);
    match &f.recorded {
        Some(facts) => {
            let words = RetryCommandWords {
                command: o.command.clone(),
                path: from_base(o.base, test_path(&f.check)),
            };
            out.push(squeal_text::js![
                "        ",
                recorded_text(facts, here, o.now, &words)
            ]);
        }
        None if f.recorded_unknown => {
            out.push(squeal_text::js!["        ", RECORDED_UNKNOWN_TEXT]);
        }
        None => {}
    }
}

/// What a status says of the files whose import lists are taken from the store.
pub fn unconfirmed_text(files: f64) -> String {
    let files = plural(files, "test file");
    format!("the results of {files}, as Squeal still reads what they import in this worktree")
}

/// `affected(s, command)`: the counts of `Affected checks:`.
fn affected(v: &TextView, command: &JsString) -> JsString {
    let b = &v.breakdown;
    let mut parts: Vec<String> = vec![
        counted_text(b.current.pass, "passed", b.file_current.map(|c| c.pass)),
        counted_text(
            b.pending.running,
            "running",
            b.file_pending.map(|p| p.running),
        ),
        counted_text(b.pending.queued, "queued", b.file_pending.map(|p| p.queued)),
    ];
    let unknown_files = match (v.file_level_counts, b.file_current) {
        (Some(files), Some(by)) => Some(files.unknown + by.unknown),
        _ => None,
    };
    let optional = [
        (
            b.pending.on_request.unwrap_or(0.0),
            "on request",
            b.file_pending.map(|p| p.on_request.unwrap_or(0.0)),
        ),
        (b.current.skip, "skipped", b.file_current.map(|c| c.skip)),
        (
            v.counts.stale,
            "stale",
            v.file_level_counts.map(|c| c.stale),
        ),
        (
            v.counts.unknown + b.current.unknown,
            "unknown",
            unknown_files,
        ),
    ];
    for (count, label, file_level) in optional {
        if count > 0.0 {
            parts.push(counted_text(count, label, file_level));
        }
    }
    squeal_text::js![
        parts.join(", "),
        slow_affected_text(v.slow_pending.as_ref(), command),
        fresh_text(b)
    ]
}

/// `freshText(s)`: the test files without checks running now, when any is.
fn fresh_text(b: &Breakdown) -> String {
    let files = b.without_checks_pending;
    let running = js_min(files, b.without_checks_running.unwrap_or(0.0));
    if running == 0.0 {
        return String::new();
    }
    format!(
        "; {} without checks yet: {} running, {} queued",
        plural(files, "test file"),
        num(running),
        num(files - running)
    )
}

/// `owedLine(s)`: the checkpoint a stopped daemon owes the next.
fn owed_line(v: &TextView) -> Option<JsString> {
    let c = v.work.checkpoint.as_ref().filter(|_| v.owed)?;
    let what = if c.run_all {
        format!("`run --all` requested at revision {}", num(c.revision))
    } else {
        format!("the baseline from revision {}", num(c.revision))
    };
    let done = format!("{} of {} done", num(c.done), plural(c.total, "test file"));
    Some(
        format!(
            "Checkpoint owed: {what}, {done} when its daemon stopped; the next daemon resumes it"
        )
        .into(),
    )
}

/// `excludedLine(s)`: the Vitest projects and the `vitest.exclude` globs Squeal never runs.
fn excluded_lines(v: &TextView) -> Vec<JsString> {
    let mut out = Vec::new();
    if !v.vitest_excluded.is_empty() {
        out.push(squeal_text::js![
            "Not run: Vitest ",
            excluded_projects_text(&v.vitest_excluded).text,
            ", excluded by squeal.config.json"
        ]);
    }
    if !v.vitest_excluded_files.is_empty() {
        out.push(squeal_text::js![
            "Not run: ",
            excluded_files_text(&v.vitest_excluded_files),
            ", excluded by squeal.config.json"
        ]);
    }
    out
}

/// `listText(parts)`: `a, b and c`.
fn list_text(parts: &[String]) -> String {
    match parts.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => parts.concat(),
    }
}

/// `formatUnavailable(result, command)`: the message with its first unit upper-cased, then the
/// config problems and ignored keys.
fn format_unavailable(value: &Value, o: &FormatOptions<'_>) -> Decoded<JsString> {
    let f = Fields::of(value, "result")?;
    let message = f.req("message", text)?;
    let config = squeal_text::detail::config::ConfigView::decode(value, "result")?;
    let mut lines = vec![capitalize_first(&message)];
    lines.extend(config_problems_line(&config, o.command));
    lines.extend(ignored_config_lines(&config, o.command, o.own));
    Ok(squeal_text::js![squeal_text::js::join(&lines, "\n"), "\n"])
}

/// `` `${m.charAt(0).toUpperCase()}${m.slice(1)}` `` for an ASCII first unit; every message
/// starts with `status unavailable` (`open::Unavailable`), so a non-ASCII one is not reached.
fn capitalize_first(message: &JsString) -> JsString {
    let mut units: Vec<u16> = message.units().collect();
    if let Some(first) = units.first_mut()
        && (u16::from(b'a')..=u16::from(b'z')).contains(first)
    {
        *first -= 32;
    }
    JsString::from_utf16(units)
}

/// `f.validity` as TypeScript prints it.
fn validity_name(v: Validity) -> &'static str {
    match v {
        Validity::Current => "current",
        Validity::Pending => "pending",
        Validity::Stale => "stale",
        Validity::Unknown => "unknown",
    }
}

/// `check.testPath`.
fn test_path(check: &CheckId) -> &JsString {
    match check {
        CheckId::Test { test_path, .. }
        | CheckId::File { test_path, .. }
        | CheckId::Setup { test_path, .. } => test_path,
    }
}

#[cfg(test)]
mod tests {
    use super::{capitalize_first, list_text};
    use squeal_json::JsString;

    #[test]
    fn lists_with_and_before_the_last() {
        let parts = |p: &[&str]| p.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(list_text(&parts(&[])), "");
        assert_eq!(list_text(&parts(&["a"])), "a");
        assert_eq!(list_text(&parts(&["a", "b"])), "a and b");
        assert_eq!(list_text(&parts(&["a", "b", "c"])), "a, b and c");
    }

    #[test]
    fn capitalizes_the_first_unit() {
        assert_eq!(capitalize_first(&"status x".into()), "Status x");
        assert_eq!(capitalize_first(&JsString::new()), "");
        assert_eq!(capitalize_first(&"É".into()), "É");
    }
}
