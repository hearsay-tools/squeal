//! The original registration, without proof that the workspace still matches it.
use super::{
    Display, Failure, Header, J, More, Registration, RenderError, Value,
    registration::{Form, Scope},
};
use squeal_text::{
    decode::{DecodeError, Decoded},
    js,
    js::num,
    views::Lane,
    words::plural,
};

/// The owner must first verify the original local evidence. This view cannot
/// issue a fresh header, deliver changes, or make a Stop decision.
pub struct RecordedHeader(Header);

fn nonnegative_integer(n: f64) -> bool {
    (0.0..=9_007_199_254_740_991.).contains(&n) && n.fract() == 0.
}

// A contradictory lane can suppress a necessary run command. Never repair it
// by guessing which of the counts or observation revisions to believe.
fn valid_lane(l: &Lane, revision: f64) -> bool {
    if ![l.test_files, l.current, l.pending, l.not_run]
        .into_iter()
        .all(nonnegative_integer)
        || l.test_files != l.current + l.pending + l.not_run
    {
        return false;
    }
    match l.current_at {
        None => l.current == 0. && l.current_up_to.is_none(),
        Some(at) => {
            l.current > 0.
                && nonnegative_integer(at)
                && at <= revision
                && l.current_up_to
                    .is_none_or(|end| nonnegative_integer(end) && end >= at && end <= revision)
        }
    }
}

impl RecordedHeader {
    pub fn decode(v: &Value) -> Decoded<Self> {
        let h = Header::fields(v)?;
        if h.listed && h.counts.is_none() {
            return Err(DecodeError("missing recorded test file counts".into()));
        }
        let t = &h.tiers;
        if !nonnegative_integer(t.revision)
            || h.counts.is_some_and(|f| {
                ![f.current, f.pending, f.stale, f.unknown]
                    .into_iter()
                    .all(nonnegative_integer)
            })
            || t.slow_tier
                .as_ref()
                .is_some_and(|s| !valid_lane(&s.lane, t.revision))
            || t.group_tiers.iter().flatten().any(|g| {
                !valid_lane(&g.lane, t.revision) || !g.requested.is_none_or(nonnegative_integer)
            })
        {
            return Err(DecodeError(
                "invalid recorded revision or tier counts".into(),
            ));
        }
        Ok(Self(h))
    }

    pub fn slow_mark(&self) -> Option<String> {
        self.0.slow_mark()
    }

    pub fn group_mark(&self) -> Option<String> {
        self.0.group_mark()
    }
}

impl Header {
    pub(super) fn recorded_files(&self, c: &J) -> Option<J> {
        let f = self.counts.filter(|_| self.listed)?;
        let total = f.current + f.pending + f.stale + f.unknown;
        if total == 0. {
            return Some(self.with_failed("the daemon listed no test files.".into()));
        }
        let mut line = js![
            num(f.current),
            " of ",
            plural(total, "test file"),
            " matched recorded inputs"
        ];
        if f.current < total {
            line.push_js(&js![", and `", c, " status` counts the rest"]);
        }
        line.push_str(".");
        Some(self.with_failed(line))
    }
}

/// Use only the same seed's ordered failures, registration time and visible side lines.
pub struct RecordedRegistration<'a> {
    pub header: &'a RecordedHeader,
    pub known: &'a [Failure],
    pub more: More,
    pub worktree: &'a J,
    pub now: f64,
    pub code: Option<&'a J>,
    pub lint: Option<&'a J>,
    pub ignored_config: &'a [J],
}

impl RecordedRegistration<'_> {
    fn view(&self) -> Result<Registration<'_>, RenderError> {
        let revision = self.header.0.tiers.revision;
        if self
            .known
            .iter()
            .any(|f| !nonnegative_integer(f.observed_at) || f.observed_at > revision)
        {
            return Err(RenderError::Incomplete);
        }
        Ok(Registration {
            header: &self.header.0,
            known: self.known,
            more: self.more,
            worktree: self.worktree,
            now: self.now,
            code: self.code,
            lint: self.lint,
            ignored_config: self.ignored_config,
        })
    }

    pub fn status(&self, d: &Display) -> Result<J, RenderError> {
        self.view()?.head(d, Scope::Recorded, Form::Status)
    }

    pub fn render(&self, d: &Display, max: usize) -> Result<J, RenderError> {
        self.render_complete(d, max)
    }

    /// Check the entire history before treating a packing miss as size alone.
    pub fn render_first_stop(&self, d: &Display, room: usize) -> Result<J, RenderError> {
        self.view()?.first_stop(d, room, Scope::Recorded)
    }

    /// A complete omission disclosure may fit in place of detail. Never clip scope or advice.
    pub fn render_complete(&self, d: &Display, max: usize) -> Result<J, RenderError> {
        self.view()?.complete(d, max, Scope::Recorded)
    }
}
