mod reasons;
pub use reasons::{StopNames, full_suite_reason, known_failures_reason};
mod overflow;

use super::{Display, Failure, Header, J, More, RenderError, failures};
use crate::news::{Rendered, assemble};
use squeal_text::{
    detail::checks::*,
    js,
    js::num,
    words::{plural, shell_word},
};

pub struct Registration<'a> {
    pub header: &'a Header,
    pub known: &'a [Failure],
    /// Known failures after `known`, counted only.
    pub more: More,
    pub worktree: &'a J,
    pub now: f64,
    /// Visible registration lines only. No pending count/lint progress here.
    pub code: Option<&'a J>,
    pub lint: Option<&'a J>,
    pub ignored_config: &'a [J],
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    Standard,
    Recorded,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    Status,
    Preview,
    Full,
    Compact,
    Brief,
}

impl Registration<'_> {
    pub(super) fn head(&self, d: &Display, scope: Scope, form: Form) -> Result<J, RenderError> {
        let stop = form == Form::Status;
        let h = self.header;
        let recorded = scope == Scope::Recorded;
        let parts = h.parts_with_results(
            d,
            None,
            recorded && !(self.known.is_empty() && self.more.is_empty()),
            form,
        )?;
        let mut lines = vec![js![
            "SQUEAL · ",
            if stop { "status" } else { "registered" },
            " at revision ",
            h.revision()
        ]];
        if recorded && form == Form::Brief {
            lines[0].push_str("; workspace not confirmed.");
        } else if recorded {
            lines.push(js![
                "Recorded at revision ",
                h.revision(),
                "; workspace not confirmed."
            ]);
        }
        lines.extend(parts.line);
        lines.extend(summary(h, (self.known, self.more), d.command, form, scope)?);
        if recorded && !parts.tiers.is_empty() && (form != Form::Brief || h.needs_legend()) {
            lines.push("Recorded tiers: “current” means matched recorded inputs. Revisions show when results were observed.".into());
        }
        lines.extend(parts.tiers);
        if h.left_out > 0 {
            lines.push(js![
                "Not shown, too long: ",
                plural(h.left_out as f64, "part"),
                " of this status. `",
                d.command,
                " status` shows all of it."
            ]);
        }
        if !stop {
            lines.extend(h.optimizer.clone());
            lines.extend(self.code.cloned());
            lines.extend(self.lint.cloned());
            lines.extend_from_slice(self.ignored_config);
        }
        Ok(js::join(&lines, "\n"))
    }

    pub fn status(&self, d: &Display) -> Result<J, RenderError> {
        self.head(d, Scope::Standard, Form::Status)
    }

    pub fn render(&self, d: &Display, max: usize) -> Result<J, RenderError> {
        self.report(d, max, Scope::Standard, Form::Preview)
    }

    /// Do not clear registration debt for an overlong head or a clipped disclosure.
    pub fn render_complete(&self, d: &Display, max: usize) -> Result<J, RenderError> {
        self.complete(d, max, Scope::Standard)
    }

    /// Debtless first Stop only. Reserve host room for complete forms first.
    pub fn render_first_stop(&self, d: &Display, room: usize) -> Result<J, RenderError> {
        self.first_stop(d, room, Scope::Standard)
    }

    pub(super) fn first_stop(
        &self,
        d: &Display,
        room: usize,
        scope: Scope,
    ) -> Result<J, RenderError> {
        // Only packing can be incomplete here. Recorded evidence was checked
        // before entry. Preview still requires all the normal header proofs.
        match self.complete(d, room, scope) {
            Err(RenderError::Incomplete) => {
                self.report(d, super::MESSAGE_CAP, scope, Form::Preview)
            }
            result => result,
        }
    }

    fn report(&self, d: &Display, max: usize, scope: Scope, form: Form) -> Result<J, RenderError> {
        let c = d.command;
        let out = self.head(d, scope, form)?;
        let (shared, line) = failures::shared(self.known, self.more.total(), form);
        let advised = self.known.iter().filter(|f| f.recorded.is_some()).count() >= 2;
        let mut end = J::new();
        let shared_status = form == Form::Brief && self.header.partial_counts().is_some();
        if shared_status {
            end.push_js(&js!["\n\nSee `", c, " status`."]);
        }
        if let Some(l) = line {
            end.push_js(&js!["\n\n", l])
        }
        if advised && let Some(l) = failures::advice(self.known, c) {
            end.push_js(&js!["\n\n", l])
        }
        if let Some(first) = self.known.first() {
            end.push_js(&js![
                "\n\nFull output: ",
                c,
                " why ",
                shell_word(&first.name(form))
            ]);
        }
        let blocks = self
            .known
            .iter()
            .map(|f| f.block(self, c, advised, shared, scope, form));
        // One block that never fits: what follows `known` is always disclosed.
        let rest = (!self.more.is_empty()).then(|| J::from(" ".repeat(max)));
        let blocks: Vec<_> = blocks.chain(rest).collect();
        let omitted =
            |i: usize| overflow::notice(&self.known[i..], self.more, c, form, shared_status);
        if matches!(form, Form::Compact | Form::Brief) {
            return overflow::pack(out, blocks.into_iter(), omitted, end, max);
        }
        let report: Rendered = assemble(out, blocks.into_iter(), omitted, end, max);
        if form == Form::Preview {
            return Ok(report.text);
        }
        report.complete().ok_or(RenderError::Incomplete)
    }
}

pub fn known_lines(h: &Header, fs: &[Failure], c: &J, stop: bool) -> Result<Vec<J>, RenderError> {
    summary(
        h,
        (fs, More::default()),
        c,
        if stop { Form::Status } else { Form::Full },
        Scope::Standard,
    )
}

fn summary(
    h: &Header,
    (fs, more): (&[Failure], More),
    c: &J,
    form: Form,
    scope: Scope,
) -> Result<Vec<J>, RenderError> {
    if scope == Scope::Standard {
        prove(h, fs, more)?;
    }
    let files = match (form, h.partial_counts()) {
        (Form::Brief, Some((n, total))) => {
            let state = match scope {
                Scope::Recorded => " matched recorded inputs.",
                Scope::Standard if h.unconfirmed > 0. => {
                    " with a result, not all confirmed yet, so a failure may still come."
                }
                Scope::Standard => " current (run on the files as they are now).",
            };
            Some(js![num(n), "/", plural(total, "test file"), state])
        }
        _ => match scope {
            Scope::Standard => h.current_files(c),
            Scope::Recorded => h.recorded_files(c),
        },
    };
    let mut lines = vec![];
    let current: Vec<_> = fs
        .iter()
        .filter(|f| f.validity == Validity::Current)
        .collect();
    if h.listed || !fs.is_empty() || !more.is_empty() {
        let all = current.len() + more.of(Validity::Current);
        let count = if form == Form::Status && !current.is_empty() {
            let names: Vec<_> = current
                .iter()
                .take(5)
                .map(|f| f.name(Form::Status))
                .collect();
            let rest = if all > names.len() {
                js![
                    format!(" and {} more; `", all - names.len()),
                    c,
                    " status` lists every one"
                ]
            } else {
                J::new()
            };
            js![all.to_string(), " (", js::join(&names, ", "), rest, ")"]
        } else {
            match more.parts(fs, Some(Validity::Current)) {
                (0, _) => "0".into(),
                (n, parts) => format!("{n} ({parts})").into(),
            }
        };
        let mut line = js!["Known failures: ", count];
        if let Some(files) = files {
            line.push_js(&js!["; ", files])
        }
        lines.push(line);
    }
    let mut validities: Vec<_> = fs.iter().map(|f| f.validity).collect();
    if scope == Scope::Recorded {
        // TS groups Unknown with Stale. Absence of a classification is not a mismatch.
        validities.retain(|v| *v != Validity::Unknown);
        let unknown = fs.len() - validities.len() + more.of(Validity::Unknown);
        if unknown > 0 {
            lines.push(js!["Failures with unknown validity: ", unknown.to_string()]);
        }
    }
    let mut counts = known_failure_counts(&validities);
    counts.pending += more.of(Validity::Pending) as f64;
    counts.stale += more.of(Validity::Stale) as f64;
    if scope == Scope::Standard {
        counts.stale += more.of(Validity::Unknown) as f64;
    }
    lines.extend(earlier_failures_lines(counts).into_iter().map(J::from));
    Ok(lines)
}

fn prove(h: &Header, fs: &[Failure], more: More) -> Result<(), RenderError> {
    if !h.fresh
        && (more.of(Validity::Current) > 0 || fs.iter().any(|f| f.validity == Validity::Current))
    {
        return Err(RenderError::NeedsFreshProof);
    }
    Ok(())
}
