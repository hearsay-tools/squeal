//! `src/core/status/checks.ts`: checks counted apart (spec 005 D1), the count of a `Known
//! failures:` line and what is not current after it (011 C6 as amended), and the parts of a
//! count (`partsSuffix`, `countedText`).

use squeal_json::{JsString, Value};

use crate::check::CheckId;
use crate::daemon::Daemon;
use crate::decode::{Decoded, Fields, boolean, list, number, one_of, only_true, text};
use crate::detail::remote::{DORMANT_REASON, DORMANT_UNLISTED, lease_wait_unlisted};
use crate::js;
use crate::js::num;
use crate::words::plural;

/// `CheckCounts`: checks counted apart; `setups` only when one failed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CheckCounts {
    pub tests: f64,
    pub test_files: f64,
    pub setups: Option<f64>,
}

/// `countChecks(checks)`.
pub fn count_checks(checks: &[CheckId]) -> CheckCounts {
    let test_files = checks
        .iter()
        .filter(|c| matches!(c, CheckId::File { .. }))
        .count() as f64;
    let setups = checks
        .iter()
        .filter(|c| matches!(c, CheckId::Setup { .. }))
        .count() as f64;
    CheckCounts {
        tests: checks.len() as f64 - test_files - setups,
        test_files,
        setups: (setups > 0.0).then_some(setups),
    }
}

/// `checkPartsText(counts, fileLevel)`: `10 tests, 4 test files loaded`, a zero part left out.
pub fn check_parts_text(counts: CheckCounts, file_level: &str) -> String {
    let setups = counts.setups.unwrap_or(0.0);
    let mut parts = Vec::new();
    if counts.tests > 0.0 {
        parts.push(plural(counts.tests, "test"));
    }
    if counts.test_files > 0.0 {
        parts.push(format!(
            "{} {file_level}",
            plural(counts.test_files, "test file")
        ));
    }
    if setups > 0.0 {
        parts.push(plural(setups, "global setup"));
    }
    parts.join(", ")
}

/// `partsSuffix(count, fileLevel, fileLevelWord)`: ` (10 tests, 4 test files loaded)`; empty for
/// a zero count or an unknown `fileLevel`.
pub fn parts_suffix(count: f64, file_level: Option<f64>, word: Option<&str>) -> String {
    let Some(file_level) = file_level else {
        return String::new();
    };
    if count == 0.0 {
        return String::new();
    }
    let counts = CheckCounts {
        tests: count - file_level,
        test_files: file_level,
        setups: None,
    };
    format!(" ({})", check_parts_text(counts, word.unwrap_or("loaded")))
}

/// `countedText(count, label, fileLevel)`: `14 passed (10 tests, 4 test files loaded)`.
pub fn counted_text(count: f64, label: &str, file_level: Option<f64>) -> String {
    format!(
        "{} {label}{}",
        num(count),
        parts_suffix(count, file_level, None)
    )
}

/// `failureCountText(checks)`: `3 (2 tests, 1 test file that did not load)`, or `0`.
pub fn failure_count_text(checks: &[CheckId]) -> String {
    if checks.is_empty() {
        return "0".to_owned();
    }
    format!(
        "{} ({})",
        checks.len(),
        check_parts_text(count_checks(checks), "that did not load")
    )
}

/// `Validity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Validity {
    Current,
    Pending,
    Stale,
    Unknown,
}

impl Validity {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        use Validity::*;
        one_of(
            value,
            what,
            &[
                ("current", Current),
                ("pending", Pending),
                ("stale", Stale),
                ("unknown", Unknown),
            ],
        )
    }
}

/// `FailuresByValidity`: any validity but `current` and `pending` is stale.
#[derive(Debug, Clone, PartialEq)]
pub struct ByValidity<T> {
    pub current: Vec<T>,
    pub pending: Vec<T>,
    pub stale: Vec<T>,
}

/// `splitByValidity(failures)`, each item's validity read by `validity`.
pub fn split_by_validity<T: Clone>(
    items: &[T],
    validity: impl Fn(&T) -> Validity,
) -> ByValidity<T> {
    let of = |keep: &dyn Fn(Validity) -> bool| -> Vec<T> {
        items
            .iter()
            .filter(|i| keep(validity(i)))
            .cloned()
            .collect()
    };
    ByValidity {
        current: of(&|v| v == Validity::Current),
        pending: of(&|v| v == Validity::Pending),
        stale: of(&|v| v != Validity::Current && v != Validity::Pending),
    }
}

/// `KnownFailureCounts`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KnownFailureCounts {
    pub current: f64,
    pub pending: f64,
    pub stale: f64,
}

impl KnownFailureCounts {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(KnownFailureCounts {
            current: f.req("current", number)?,
            pending: f.req("pending", number)?,
            stale: f.req("stale", number)?,
        })
    }
}

/// `knownFailureCounts(failures)` of the failures' validities.
pub fn known_failure_counts(validities: &[Validity]) -> KnownFailureCounts {
    let split = split_by_validity(validities, |v| *v);
    KnownFailureCounts {
        current: split.current.len() as f64,
        pending: split.pending.len() as f64,
        stale: split.stale.len() as f64,
    }
}

/// `earlierFailuresLines(counts)`: the line after `Known failures:`, only with earlier failures.
pub fn earlier_failures_lines(counts: KnownFailureCounts) -> Vec<String> {
    if counts.pending + counts.stale == 0.0 {
        return Vec::new();
    }
    vec![format!(
        "Earlier failures: {} pending rerun, {} stale (not counted until a rerun fails)",
        num(counts.pending),
        num(counts.stale)
    )]
}

/// `ValidityCounts`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValidityCounts {
    pub current: f64,
    pub pending: f64,
    pub stale: f64,
    pub unknown: f64,
}

impl ValidityCounts {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(ValidityCounts {
            current: f.req("current", number)?,
            pending: f.req("pending", number)?,
            stale: f.req("stale", number)?,
            unknown: f.req("unknown", number)?,
        })
    }

    fn of(&self, v: Validity) -> f64 {
        match v {
            Validity::Current => self.current,
            Validity::Pending => self.pending,
            Validity::Stale => self.stale,
            Validity::Unknown => self.unknown,
        }
    }
}

/// `PendingByPhase`: `onRequest` absent when zero and in payloads before the field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PendingByPhase {
    pub running: f64,
    pub queued: f64,
    pub on_request: Option<f64>,
}

impl PendingByPhase {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(PendingByPhase {
            running: f.req("running", number)?,
            queued: f.req("queued", number)?,
            on_request: f.opt("onRequest", number)?,
        })
    }
}

/// The `StatusHeader` fields `notCurrentText` reads.
#[derive(Debug, Clone, PartialEq)]
pub struct NotCurrentHeader {
    pub revision: f64,
    pub counts: ValidityCounts,
    pub file_level_counts: Option<ValidityCounts>,
    pub test_file_counts: Option<ValidityCounts>,
    pub test_files_by_phase: Option<PendingByPhase>,
    pub tests_by_phase: Option<PendingByPhase>,
    pub daemon: Option<Daemon>,
    pub test_files_listed: Option<bool>,
    /// `remoteState === "dormant"`, its one value.
    pub remote_dormant: bool,
    pub remote_lease_wait: Option<JsString>,
    pub runner_part_pending: Option<bool>,
    pub awaiting_install: Option<bool>,
    pub failed_runners: Option<JsString>,
    /// So many files can have a result of other imports: a daemon that starts takes
    /// each import list from the store, and its runner confirms it later (032-1425).
    pub unconfirmed: f64,
    /// The daemon did not say how many: so many can it be.
    pub unconfirmed_untold: bool,
}

/// `remoteState?: "dormant"`: present is dormant, any other value fails.
pub(crate) fn dormant_state(f: &Fields<'_>) -> Decoded<bool> {
    Ok(
        f.opt("remoteState", |v, w| one_of(v, w, &[("dormant", ())]))?
            .is_some(),
    )
}

/// `failedRunners`: why a runner has no listing, as one clause (003-52). Absent when none failed.
pub fn failed_runners(f: &Fields<'_>) -> Decoded<Option<JsString>> {
    let messages = f.opt("failedRunners", |v, w| {
        list(v, w, |v, w| Fields::of(v, w)?.req("message", text))
    })?;
    Ok(messages
        .filter(|m| !m.is_empty())
        .map(|m| js::join(&m, "; ")))
}

impl NotCurrentHeader {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(NotCurrentHeader {
            revision: f.req("revision", number)?,
            counts: f.req("counts", ValidityCounts::decode)?,
            file_level_counts: f.opt("fileLevelCounts", ValidityCounts::decode)?,
            test_file_counts: f.opt("testFileCounts", ValidityCounts::decode)?,
            test_files_by_phase: f.opt("testFilesByPhase", PendingByPhase::decode)?,
            tests_by_phase: f.opt("testsByPhase", PendingByPhase::decode)?,
            daemon: f.opt("daemon", Daemon::decode)?,
            test_files_listed: f.opt("testFilesListed", boolean)?,
            remote_dormant: dormant_state(&f)?,
            remote_lease_wait: f.opt("remoteLeaseWait", text)?,
            runner_part_pending: f.opt("runnerPartPending", boolean)?,
            awaiting_install: f.opt("awaitingInstall", boolean)?,
            failed_runners: failed_runners(&f)?,
            unconfirmed: f.opt("unconfirmedImports", number)?.unwrap_or_default(),
            unconfirmed_untold: f.opt(UNCONFIRMED_UNTOLD, only_true)?.is_some(),
        })
    }
}

/// The mark of a status whose daemon did not say how many import lists are open.
pub const UNCONFIRMED_UNTOLD: &str = "unconfirmedUntold";

/// What any count of all test files says while import lists are open: that it is no pass
/// yet, and what helps (032-1425). In the sentence of the count, also in a hook's.
/// `untold`: the daemon did not say in time whether any is open.
pub fn unconfirmed_text(files: f64, untold: bool, command: &JsString) -> JsString {
    let (verb, what) = match files {
        1.0 => ("is", "it imports"),
        _ => ("are", "they import"),
    };
    let files = plural(files, "test file");
    js![
        if untold {
            format!("the daemon did not say in time whether {files} {verb} confirmed, ")
        } else {
            format!("{files} {verb} not confirmed yet, as Squeal still reads what {what} here, ")
        },
        "so a failure may still come (`",
        command,
        " status --wait <test file>` waits for the confirmed result of one)"
    ]
}

/// `notCurrentText(header)`: `; not current: 8 of 10 test files (2 queued, 6 stale), 80 tests
/// (20 queued, 60 stale)`, or why the files are not listed; empty without `testFileCounts`.
pub fn not_current_text(header: &NotCurrentHeader, command: &JsString) -> JsString {
    let Some(files) = header.test_file_counts else {
        return JsString::new();
    };
    if header.test_files_listed == Some(false) {
        if let Some(why) = &header.failed_runners {
            return js!["; ", why];
        }
        if !header.remote_dormant {
            return "; the daemon has not listed this worktree's test files yet".into();
        }
        return match &header.remote_lease_wait {
            None => format!("; {DORMANT_UNLISTED}").into(),
            Some(pools) => js!["; ", lease_wait_unlisted(pools)],
        };
    }
    let mut parts: Vec<JsString> = Vec::new();
    let unlisted = header.runner_part_pending == Some(true);
    if header.unconfirmed > 0.0 {
        let untold = header.unconfirmed_untold;
        parts.push(unconfirmed_text(header.unconfirmed, untold, command));
    }
    parts.push(files_text(header, files, unlisted).into());
    if unlisted {
        parts.push(
            format!(
                "revision {} is not listed yet, so test files it adds are not counted",
                num(header.revision)
            )
            .into(),
        );
    }
    parts.extend(header.failed_runners.clone());
    if header.remote_dormant {
        parts.push(match &header.remote_lease_wait {
            None => format!("remote {DORMANT_REASON}").into(),
            Some(pools) => js!["remote dormant, waiting for a lease (", pools, ")"],
        });
    }
    js!["; ", js::join(&parts, "; ")]
}

fn files_text(header: &NotCurrentHeader, files: ValidityCounts, unlisted: bool) -> String {
    let total = files.current + files.pending + files.stale + files.unknown;
    if total > files.current {
        let (running, queued, on_request) =
            split_pending(files.pending, header.test_files_by_phase);
        let file_parts = parts_text([running, queued, on_request, files.stale, files.unknown]);
        return format!(
            "not current: {} of {} ({file_parts}){}",
            num(total - files.current),
            plural(total, "test file"),
            tests_text(header)
        );
    }
    if total == 0.0 {
        return "the daemon listed no test files".to_owned();
    }
    if header.unconfirmed > 0.0 {
        return format!("{} with a result", plural(total, "test file"));
    }
    let live = matches!(&header.daemon, Some(Daemon::Alive(a)) if a.late.is_none());
    if unlisted || !live || header.awaiting_install == Some(true) || header.failed_runners.is_some()
    {
        return format!("{} current", plural(total, "test file"));
    }
    format!("all {} current", plural(total, "test file"))
}

/// `testsText(header)`: `, 80 tests (20 queued, 60 stale)`, or empty.
fn tests_text(header: &NotCurrentHeader) -> String {
    let tests =
        |v: Validity| header.counts.of(v) - header.file_level_counts.map_or(0.0, |f| f.of(v));
    let (running, queued, on_request) =
        split_pending(tests(Validity::Pending), header.tests_by_phase);
    let parts = [
        running,
        queued,
        on_request,
        tests(Validity::Stale),
        tests(Validity::Unknown),
    ];
    let total = parts[0] + parts[1] + parts[2] + parts[3] + parts[4];
    if total == 0.0 {
        return String::new();
    }
    format!(", {} ({})", plural(total, "test"), parts_text(parts))
}

/// `splitPending(pending, phases)`: all queued without phases.
fn split_pending(pending: f64, phases: Option<PendingByPhase>) -> (f64, f64, f64) {
    match phases {
        None => (0.0, pending, 0.0),
        Some(p) => (p.running, p.queued, p.on_request.unwrap_or(0.0)),
    }
}

/// `NOT_CURRENT`'s words, in order.
const NOT_CURRENT: [&str; 5] = ["running", "queued", "on request", "stale", "unknown"];

/// `partsText(parts)`: `2 queued, 98 on request, 6 stale`, zeros (and `NaN`) left out.
fn parts_text(parts: [f64; 5]) -> String {
    parts
        .iter()
        .zip(NOT_CURRENT)
        .filter(|(n, _)| **n > 0.0)
        .map(|(n, word)| format!("{} {word}", num(*n)))
        .collect::<Vec<_>>()
        .join(", ")
}
