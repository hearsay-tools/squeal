//! The original registration, without proof that the workspace still matches it.
use super::{
    Display, Failure, Header, J, RenderError, Value,
    registration::{Scope, details, summary},
};
use squeal_text::{
    decode::{DecodeError, Decoded},
    js,
    js::num,
    words::plural,
};

/// The owner must first verify the original local evidence. This view cannot
/// issue a fresh header, deliver changes, or make a Stop decision.
pub struct RecordedHeader(Header);

impl RecordedHeader {
    pub fn decode(v: &Value) -> Decoded<Self> {
        let h = Header::fields(v)?;
        if h.listed && h.counts.is_none() {
            return Err(DecodeError("missing recorded test file counts".into()));
        }
        Ok(Self(h))
    }

    pub fn slow_mark(&self) -> Option<String> {
        self.0.slow_mark()
    }

    pub fn group_mark(&self) -> Option<String> {
        self.0.group_mark()
    }

    fn files(&self, c: &J) -> Option<J> {
        let f = self.0.counts.filter(|_| self.0.listed)?;
        let total = f.current + f.pending + f.stale + f.unknown;
        if total == 0. {
            return Some("the daemon listed no test files.".into());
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
        Some(line)
    }
}

/// Use only the same seed's ordered failures, registration time and visible side lines.
pub struct RecordedRegistration<'a> {
    pub header: &'a RecordedHeader,
    pub known: &'a [Failure],
    pub worktree: &'a J,
    pub now: f64,
    pub code: Option<&'a J>,
    pub lint: Option<&'a J>,
    pub ignored_config: &'a [J],
}

impl RecordedRegistration<'_> {
    fn head(&self, d: &Display, stop: bool) -> Result<J, RenderError> {
        let h = &self.header.0;
        let parts = h.parts(d, None)?;
        let mut lines = vec![
            js![
                "SQUEAL · ",
                if stop { "status" } else { "registered" },
                " at revision ",
                h.revision()
            ],
            js![
                "Recorded at revision ",
                h.revision(),
                "; workspace not confirmed."
            ],
        ];
        lines.extend(parts.line);
        lines.extend(summary(
            h,
            self.known,
            d.command,
            stop,
            self.header.files(d.command),
        ));
        if !parts.tiers.is_empty() {
            lines.push("Recorded tiers: current means a match to recorded inputs, with the revision observed.".into());
        }
        lines.extend(parts.tiers);
        if !stop {
            lines.extend(h.optimizer.clone());
            lines.extend(self.code.cloned());
            lines.extend(self.lint.cloned());
            lines.extend_from_slice(self.ignored_config);
        }
        Ok(js::join(&lines, "\n"))
    }

    pub fn status(&self, d: &Display) -> Result<J, RenderError> {
        self.head(d, true)
    }

    pub fn render(&self, d: &Display, max: usize) -> Result<J, RenderError> {
        self.render_complete(d, max)
    }

    /// A complete omission disclosure may fit in place of detail. Never clip scope or advice.
    pub fn render_complete(&self, d: &Display, max: usize) -> Result<J, RenderError> {
        details(
            self.head(d, false)?,
            self.known,
            self.worktree,
            self.now,
            d.command,
            max,
            Scope::Recorded,
        )
        .complete()
        .ok_or(RenderError::Incomplete)
    }
}
