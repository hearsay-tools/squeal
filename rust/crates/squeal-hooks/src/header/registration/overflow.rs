//! Overflow only. Keep each open group's name in its runnable command instead
//! of spending the budget on both a label and the very same name again.
use super::{Display, Form, Header, J, Registration, RenderError, Scope};
use squeal_text::{
    group::{group_run_text, group_tier_text, requested_of},
    js,
    js::num,
    slow::current_text,
    views::{GroupTier, Moment},
    words::{duration_text, plural},
};

impl Registration<'_> {
    pub(in crate::header) fn complete(
        &self,
        d: &Display,
        max: usize,
        scope: Scope,
    ) -> Result<J, RenderError> {
        // Bound command fan-out before constructing any tier strings. Even the
        // shortest form needs a distinct run command for every open group.
        let mut room = max;
        let command = d.command.len_utf16();
        for g in self.header.open_groups() {
            room = room
                .checked_sub(command + g.name.len_utf16() + "` run  --wait 60000`".len())
                .ok_or(RenderError::Incomplete)?;
        }
        if let Some(text) = self.report(d, max, scope, Form::Full)?.complete() {
            return Ok(text);
        }
        if room == max {
            return Err(RenderError::Incomplete);
        }
        self.report(d, max, scope, Form::Compact)?
            .complete()
            .ok_or(RenderError::Incomplete)
    }
}

impl Header {
    fn open_groups(&self) -> impl Iterator<Item = &GroupTier> {
        self.tiers
            .group_tiers
            .iter()
            .flatten()
            .filter(|g| g.lane.test_files > g.lane.current)
    }

    pub(in crate::header) fn compact_groups(&self, d: &Display) -> Vec<J> {
        self.open_groups()
            .filter_map(|g| {
                let l = &g.lane;
                // Preserve full live activity, dependencies, requested paths and alternatives.
                if l.activity.is_some()
                    || requested_of(g) > 0.
                    || (l.pending > 0. && g.at != Moment::Manual)
                {
                    return group_tier_text(
                        g,
                        self.tiers.revision,
                        self.tiers.late(),
                        d.command,
                        d.zone,
                    );
                }
                let mut parts = vec![J::from(plural(l.test_files, "test file"))];
                if l.current > 0. {
                    parts.push(js![num(l.current), " ", current_text(l)]);
                }
                if l.pending > 0. {
                    let mut pending = js![num(l.pending), " pending"];
                    if let Some(paths) = &g.pending_outside
                        && paths.len() as f64 == l.pending
                    {
                        pending.push_js(&js![" (", js::join(paths, ", "), ")"]);
                    }
                    pending.push_str(", waiting for a request");
                    parts.push(pending);
                }
                if l.not_run > 0. {
                    parts.push(js![
                        num(l.not_run),
                        " not run at revision ",
                        self.revision(),
                        " (not queued)"
                    ]);
                }
                if let Some(ms) = l.stop_wait_ms {
                    parts.push(js!["Stop waits up to ", duration_text(ms)]);
                }
                parts.push(group_run_text(g, d.command, l.test_files - l.current));
                Some(js![js::join(&parts, "; "), "."])
            })
            .collect()
    }
}
