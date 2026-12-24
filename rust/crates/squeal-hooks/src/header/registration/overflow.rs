//! Overflow only. Keep each open group's name in its runnable command instead
//! of spending the budget on both a label and the very same name again.
use super::{Display, Failure, Form, Header, J, Registration, RenderError, Scope};
use squeal_text::{
    detail::checks::{check_parts_text, count_checks},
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
        for form in [Form::Full, Form::Compact, Form::Brief] {
            match self.report(d, max, scope, form) {
                Err(RenderError::Incomplete) => continue,
                result => return result,
            }
        }
        Err(RenderError::Incomplete)
    }
}

pub(super) fn notice(omitted: &[Failure], c: &J, form: Form, shared_status: bool) -> J {
    let checks: Vec<_> = omitted.iter().map(|f| f.check.clone()).collect();
    let parts = check_parts_text(count_checks(&checks), "that did not load");
    if form == Form::Brief {
        let mut notice = js![
            "Omitted failures: ",
            checks.len().to_string(),
            " (",
            parts,
            ")."
        ];
        if !shared_status {
            notice.push_js(&js![" See `", c, " status`."]);
        }
        return notice;
    }
    js![
        "Not shown: ",
        plural(checks.len() as f64, "more known failure"),
        " (",
        parts,
        "). `",
        c,
        " status` lists every known failure."
    ]
}

/// The ordinary 400-unit reserve can be too short even for the status
/// command. First try all the blocks: they can be shorter than the notice.
/// If they overflow, retain the prefix that leaves room for disclosure.
pub(super) fn pack(
    mut head: J,
    blocks: impl Iterator<Item = J>,
    omitted: impl Fn(usize) -> J,
    end: J,
    max: usize,
) -> Result<J, RenderError> {
    let mut room = max
        .checked_sub(head.len_utf16() + end.len_utf16())
        .ok_or(RenderError::Incomplete)?;
    let mut shown: Vec<J> = vec![];
    for block in blocks {
        let size = 2 + block.len_utf16();
        if size > room {
            // Counts for the whole list bound those for any suffix. Compute
            // them once, not once per candidate split of a large failure set.
            let reserve = 2 + omitted(0).len_utf16();
            while room < reserve
                && let Some(last) = shown.pop()
            {
                room += 2 + last.len_utf16();
            }
            let notice = omitted(shown.len());
            if 2 + notice.len_utf16() > room {
                return Err(RenderError::Incomplete);
            }
            shown.push(notice);
            break;
        }
        shown.push(block);
        room -= size;
    }
    for line in shown {
        head.push_str("\n\n");
        head.push_js(&line);
    }
    head.push_js(&end);
    Ok(head)
}

impl Header {
    fn open_groups(&self) -> impl Iterator<Item = &GroupTier> {
        self.tiers
            .group_tiers
            .iter()
            .flatten()
            .filter(|g| g.lane.test_files > g.lane.current)
    }

    // Only tiers that actually show results need a legend for “current”
    // and observation revisions. Keep the full legend for the slow tier.
    pub(super) fn needs_legend(&self) -> bool {
        self.tiers
            .slow_tier
            .as_ref()
            .is_some_and(|s| s.lane.test_files > 0.)
            || self.open_groups().any(|g| g.lane.current > 0.)
    }

    // Share a single status command with the omission notice. Full counts,
    // no files and unlisted inputs keep their original, distinct wording.
    pub(super) fn partial_counts(&self) -> Option<(f64, f64)> {
        let f = self.counts.filter(|_| self.listed)?;
        let total = f.current + f.pending + f.stale + f.unknown;
        (f.current < total).then_some((f.current, total))
    }

    pub(in crate::header) fn compact_groups(&self, d: &Display, brief: bool) -> Vec<J> {
        self.open_groups()
            .filter_map(|g| {
                let l = &g.lane;
                let not_queued = if l.queue_unknown { "" } else { " (not queued)" };
                // Preserve full live activity, dependencies, requested paths and alternatives.
                if l.activity.is_some()
                    || requested_of(g) > 0.
                    || (l.pending > 0. && g.at != Moment::Manual)
                {
                    let line = group_tier_text(
                        g,
                        self.tiers.revision,
                        self.tiers.late(),
                        d.command,
                        d.zone,
                    )?;
                    // Strip only the exact leading label. Do not search the
                    // text for a name that might occur in paths and commands.
                    let label = js![g.name, ": "];
                    return Some(if line.slice(0, label.len_utf16()) == label {
                        line.slice(label.len_utf16(), line.len_utf16())
                    } else {
                        line
                    });
                }
                if brief
                    && g.at == Moment::Manual
                    && l.test_files == l.not_run
                    && l.current == 0.
                    && l.pending == 0.
                    && l.stop_wait_ms.is_none()
                {
                    return Some(js![
                        plural(l.test_files, "manual test file"),
                        " not run at revision ",
                        self.revision(),
                        not_queued,
                        ". Run and wait: `",
                        d.command,
                        " run ",
                        g.name,
                        " --wait 60000`."
                    ]);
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
                        not_queued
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
