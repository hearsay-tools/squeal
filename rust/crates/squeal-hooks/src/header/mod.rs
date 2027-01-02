//! Pure hook text and consumer mark proposals. See NOTES.md for the assembly boundary.
mod changes;
mod context;
mod daemon;
mod failures;
mod holds;
mod late;
mod lines;
mod more;
mod primer;
mod recorded;
mod registration;
mod timing;
mod warning;

pub use changes::*;
pub use context::*;
pub use daemon::*;
pub use failures::Failure;
pub use late::*;
pub use lines::*;
pub use more::More;
pub use primer::*;
pub use recorded::*;
pub use registration::*;
pub use timing::*;
pub use warning::*;

use squeal_json::{JsString as J, Value};
use squeal_text::{
    daemon::{Daemon, InvalidTime},
    decode::{Decoded, Fields, boolean, list, number, text, texts},
    detail::checks::ValidityCounts,
    views::TierHeader,
    work::views::Hold,
    zone::Zone,
};

pub struct Display<'a> {
    pub command: &'a J,
    pub zone: &'a dyn Zone,
}

/// The typed fields read by hook renderers. Only the server builds these, never the hook request.
pub struct Header {
    fresh: bool,
    pub tiers: TierHeader,
    pub daemon: Option<Daemon>,
    pub short_id: Option<J>,
    pub listed: bool,
    pub counts: Option<ValidityCounts>,
    /// So many files have a result by an import list that is not confirmed here (032-1425).
    pub unconfirmed: f64,
    pub changed: Vec<J>,
    /// Changed paths after `changed`, counted only.
    pub changed_more: usize,
    pub ignored: Vec<J>,
    /// Fields that were too long to keep for a message, counted only.
    pub left_out: usize,
    pub dormant: bool,
    pub lease: Option<J>,
    pub pending: bool,
    pub runners: Option<Vec<J>>,
    pub awaiting: bool,
    pub missing: Vec<J>,
    pub install: Option<J>,
    pub installed: Option<bool>,
    pub lockfile: Option<J>,
    pub no_tests_at_edit: bool,
    pub holds: Vec<Hold>,
    pub commit: Option<J>,
    pub optimizer: Option<J>,
    pub last_suite: Option<f64>,
    /// Why a runner has no listing (003-52).
    pub failed: Option<J>,
}

impl Header {
    /// A projected StatusHeader. `fresh` means rechecked keys and outcomes, not a recent revision.
    /// Reject a quiet or historical snapshot if it still contains current-result claims.
    pub fn decode(v: &Value, fresh: bool) -> Decoded<Self> {
        let mut h = Self::fields(v)?;
        let tiers = &h.tiers;
        if !fresh
            && (h.counts.is_some_and(|c| c.current > 0.)
                || tiers
                    .slow_tier
                    .as_ref()
                    .is_some_and(|t| t.lane.current > 0.)
                || tiers
                    .group_tiers
                    .iter()
                    .flatten()
                    .any(|g| g.lane.current > 0.))
        {
            return Err(squeal_text::decode::DecodeError(
                "current counts require fresh proof".into(),
            ));
        }
        h.fresh = fresh;
        Ok(h)
    }

    fn fields(v: &Value) -> Decoded<Self> {
        let f = Fields::of(v, "header")?;
        let tiers = TierHeader::decode(v, "header")?;
        let counts = f.opt("testFileCounts", ValidityCounts::decode)?;
        Ok(Self {
            fresh: false,
            tiers,
            counts,
            unconfirmed: f.opt("unconfirmedImports", number)?.unwrap_or_default(),
            daemon: f.opt("daemon", Daemon::decode)?,
            short_id: v["daemon"]["short"]["of"].as_js_str().cloned(),
            listed: f.opt("testFilesListed", boolean)?.unwrap_or(true),
            changed: f.opt("changedPaths", texts)?.unwrap_or_default(),
            changed_more: f.opt("changedPathsMore", number)?.unwrap_or_default() as usize,
            ignored: f.opt("ignoredPaths", texts)?.unwrap_or_default(),
            left_out: f.opt("leftOut", number)?.unwrap_or_default() as usize,
            dormant: v["remoteState"] == "dormant",
            lease: f.opt("remoteLeaseWait", text)?,
            pending: f.opt("runnerPartPending", boolean)?.unwrap_or_default(),
            runners: f.opt("listingRunners", texts)?,
            awaiting: f.opt("awaitingInstall", boolean)?.unwrap_or_default(),
            missing: f.opt("missingInstalls", texts)?.unwrap_or_default(),
            install: f.opt("installCommand", text)?,
            installed: f.opt("dependenciesInstalled", boolean)?,
            lockfile: f.opt("installedLockfile", text)?,
            no_tests_at_edit: f.opt("noTestsAtEdit", boolean)?.unwrap_or_default(),
            holds: f
                .opt("holds", |v, w| list(v, w, Hold::decode))?
                .unwrap_or_default(),
            commit: f.opt("commitLine", |v, w| Fields::of(v, w)?.req("text", text))?,
            optimizer: f.opt("optimizerOff", text)?,
            failed: squeal_text::detail::checks::failed_runners(&f)?,
            last_suite: f
                .opt("fullSuite", |v, w| {
                    Fields::of(v, w)?.opt_nullable("lastCompletedRevision", number)
                })?
                .flatten(),
        })
    }

    pub fn revision(&self) -> String {
        squeal_text::js::num(self.tiers.revision)
    }
}

#[derive(Debug)]
pub enum RenderError {
    InvalidTime(InvalidTime),
    NeedsFreshProof,
    Incomplete,
}
impl From<InvalidTime> for RenderError {
    fn from(error: InvalidTime) -> Self {
        Self::InvalidTime(error)
    }
}
