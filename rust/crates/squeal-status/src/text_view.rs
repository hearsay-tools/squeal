//! The snapshot as text `status` reads it: `squeal-text`'s views, decoded once from the
//! snapshot value (`squeal-text/NOTES.md`, "Typed views"), and the few fields `formatStatus`
//! reads itself. A field of a type TypeScript's `StatusSnapshot` excludes fails here, with its
//! path, never inside a renderer.

use squeal_json::{JsString, Value};
use squeal_text::check::CheckId;
use squeal_text::decode::{Decoded, Fields, boolean, list, number, only_true, text, texts};
use squeal_text::detail::block::DetailView;
use squeal_text::detail::checks::{NotCurrentHeader, PendingByPhase, Validity, ValidityCounts};
use squeal_text::detail::code::CodeStatus;
use squeal_text::detail::config::ConfigView;
use squeal_text::detail::full_suite::FullSuiteHeader;
use squeal_text::detail::identity::IdentityView;
use squeal_text::detail::imports::ImportsView;
use squeal_text::detail::lint::LintStatus;
use squeal_text::detail::remote::UnlistedView;
use squeal_text::detail::shared::SharedStatus;
use squeal_text::retry_views::RecordedFacts;
use squeal_text::views::{SlowPending, TierHeader};
use squeal_text::work::focused_views::{SourceLocation, TestFileFrame};
use squeal_text::work::views::WorkSnapshot;

/// The `StatusSnapshot` text `status` reads.
pub struct TextView {
    pub worktree_id: JsString,
    pub identity: IdentityView,
    pub work: WorkSnapshot,
    /// `checkpoint.owed`; `false` without a checkpoint.
    pub owed: bool,
    pub unlisted: UnlistedView,
    pub known_failures: Vec<KnownFailure>,
    pub not_current: NotCurrentHeader,
    pub breakdown: Breakdown,
    pub counts: ValidityCounts,
    pub file_level_counts: Option<ValidityCounts>,
    pub slow_pending: Option<SlowPending>,
    pub full_suite: FullSuiteHeader,
    pub remote: Option<JsString>,
    pub containers: Option<JsString>,
    pub imports: ImportsView,
    pub shared: Option<SharedStatus>,
    pub tier: TierHeader,
    pub detail: DetailView,
    pub code: Option<CodeStatus>,
    pub lint: Option<LintStatus>,
    pub config: ConfigView,
    pub vitest_excluded: Vec<JsString>,
    pub vitest_excluded_files: Vec<JsString>,
}

impl TextView {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let owed = f.opt("checkpoint", |v, w| Fields::of(v, w)?.req("owed", boolean))?;
        let mut breakdown = f.req("breakdown", Breakdown::decode)?;
        breakdown.without_checks_pending = f.req("testFilesWithoutChecks", |v, w| {
            Fields::of(v, w)?.req("pending", number)
        })?;
        Ok(TextView {
            worktree_id: f.req("worktreeId", text)?,
            identity: IdentityView::decode(value, what)?,
            work: WorkSnapshot::decode(value, what)?,
            owed: owed == Some(true),
            unlisted: UnlistedView::decode(value, what)?,
            known_failures: f.req("knownFailures", |v, w| list(v, w, KnownFailure::decode))?,
            not_current: NotCurrentHeader::decode(value, what)?,
            breakdown,
            counts: f.req("counts", ValidityCounts::decode)?,
            file_level_counts: f.opt("fileLevelCounts", ValidityCounts::decode)?,
            slow_pending: f.opt("slowPending", SlowPending::decode)?,
            full_suite: FullSuiteHeader::decode(value, what)?,
            remote: f.opt("remote", text)?,
            containers: f.opt("containers", text)?,
            imports: ImportsView::decode(value, what)?,
            shared: f.opt("shared", SharedStatus::decode)?,
            tier: TierHeader::decode(value, what)?,
            detail: DetailView::decode(value, what)?,
            code: f.opt("code", CodeStatus::decode)?,
            lint: f.opt("lint", LintStatus::decode)?,
            config: ConfigView::decode(value, what)?,
            vitest_excluded: f.opt("vitestExcluded", texts)?.unwrap_or_default(),
            vitest_excluded_files: f.opt("vitestExcludedFiles", texts)?.unwrap_or_default(),
        })
    }
}

/// `KnownFailure`, the fields its lines read.
#[derive(Debug, Clone)]
pub struct KnownFailure {
    pub check: CheckId,
    pub validity: Validity,
    pub observed_at: f64,
    pub summary: JsString,
    pub location: Option<SourceLocation>,
    pub test_file_frame: Option<TestFileFrame>,
    pub recorded: Option<RecordedFacts>,
    /// `recordedUnknown?: true`.
    pub recorded_unknown: bool,
    /// Seen in a run of a file that keeps no result (032-875).
    pub unsaved: bool,
}

impl KnownFailure {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(KnownFailure {
            check: f.req("check", CheckId::decode)?,
            validity: f.req("validity", Validity::decode)?,
            observed_at: f.req("observedAt", number)?,
            summary: f.req("summary", text)?,
            location: f.nullable("location", SourceLocation::decode)?,
            test_file_frame: f.opt("testFileFrame", TestFileFrame::decode)?,
            recorded: f.opt("recorded", RecordedFacts::decode)?,
            recorded_unknown: f.opt("recordedUnknown", only_true)? == Some(true),
            unsaved: f.opt("unsaved", only_true)? == Some(true),
        })
    }
}

/// `Record<KnownOutcome, number>`.
#[derive(Debug, Clone, Copy)]
pub struct ByOutcome {
    pub pass: f64,
    pub skip: f64,
    pub unknown: f64,
}

impl ByOutcome {
    fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        f.req("fail", number)?;
        Ok(ByOutcome {
            pass: f.req("pass", number)?,
            skip: f.req("skip", number)?,
            unknown: f.req("unknown", number)?,
        })
    }
}

/// `CheckBreakdown`, the fields `Affected checks:` reads.
#[derive(Debug, Clone, Copy)]
pub struct Breakdown {
    pub current: ByOutcome,
    pub pending: PendingByPhase,
    pub file_current: Option<ByOutcome>,
    pub file_pending: Option<PendingByPhase>,
    /// `testFilesWithoutChecks.pending` of the header (`StatusHeader`), read beside the counts.
    pub without_checks_pending: f64,
    pub without_checks_running: Option<f64>,
}

impl Breakdown {
    fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(Breakdown {
            current: f.req("currentByOutcome", ByOutcome::decode)?,
            pending: f.req("pendingByPhase", PendingByPhase::decode)?,
            file_current: f.opt("fileLevelByOutcome", ByOutcome::decode)?,
            file_pending: f.opt("fileLevelByPhase", PendingByPhase::decode)?,
            without_checks_pending: 0.0,
            without_checks_running: f.opt("testFilesWithoutChecksRunning", number)?,
        })
    }
}
