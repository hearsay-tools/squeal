use super::{Changes, Display, Header, J, News, RenderError, group_kind};
use squeal_text::{js, words::plural};

/// The test title and code/lint title words come from their own delta formatters.
#[derive(Default)]
pub struct Headline<'a> {
    pub tests: Option<&'a J>,
    pub side: Option<&'a J>,
    pub side_notes: &'a [J],
    pub commit_label: Option<&'a J>,
}

const SILENT: &str = "passes stay silent unless they follow a failure";
fn saw(queued: usize, quiet: bool, done: bool, c: &J) -> J {
    let passes = if quiet {
        js![
            "no test group runs after each edit, so silence between edits is not a pass; `",
            c,
            " run <group> <path>... --wait 60000` runs the test files your paths select"
        ]
    } else {
        SILENT.into()
    };
    let count = plural(queued as f64, "test file");
    if done {
        js!["Squeal saw your edit; ", passes, "."]
    } else if quiet {
        js![
            "Squeal saw your edit, which affects ",
            count,
            "; ",
            passes,
            "."
        ]
    } else {
        js![
            "Squeal saw your edit and queued ",
            count,
            "; results arrive with later tool calls, and ",
            passes,
            "."
        ]
    }
}
impl Header {
    fn content_title(&self, n: News, h: &Headline) -> J {
        let mut words: Vec<J> = h.side.cloned().into_iter().collect();
        if n.late.is_some() {
            words.push("results for your edits are late".into())
        }
        if n.caught_up {
            words.push("caught up".into())
        }
        if let Some(q) = n.saw_edit {
            let what = if self.no_tests_at_edit || n.own.is_some_and(|o| o.owed == 0) {
                "affects"
            } else {
                "queued"
            };
            words.push(js!["your edit ", what, " ", plural(q as f64, "test file")]);
        }
        if n.counts_owed {
            words.push("first results in this worktree".into())
        }
        for g in self.tiers.group_tiers.iter().flatten() {
            let kind = group_kind(&g.lane, g.requested);
            if kind != "current" && n.groups_changed.contains(&g.name) {
                words.push(js![g.name, " group ", kind])
            }
        }
        if n.slow_changed
            && let Some(s) = &self.tiers.slow_tier
        {
            words.push(js!["slow tier ", group_kind(&s.lane, None)])
        }
        words.extend_from_slice(h.side_notes);
        if n.commit_changed
            && let Some(label) = h.commit_label
        {
            words.push(js!["commit ", label])
        }
        if words.is_empty() {
            js!["SQUEAL · revision ", self.revision()]
        } else {
            js![
                "SQUEAL · ",
                js::join(&words, "; "),
                " at revision ",
                self.revision()
            ]
        }
    }

    /// The uncapped head of formatDelta, before test blocks or side lines. Not an admission signal.
    pub fn context(
        &self,
        d: &Display,
        news: News,
        full: bool,
        changes: &Changes,
        h: Headline,
        notice: Option<&J>,
    ) -> Result<J, RenderError> {
        if !self.fresh && (news.needs_proof() || notice.is_some()) {
            return Err(RenderError::NeedsFreshProof);
        }
        let mut holds = changes.hold_lines.iter();
        let title = if let Some(own) = h
            .tests
            .or(changes.live_title.as_ref())
            .or_else(|| holds.next())
        {
            h.side
                .map_or_else(|| own.clone(), |other| js![own, "; ", other])
        } else {
            self.content_title(news, &h)
        };
        let mut lines = vec![title];
        let parts = self.parts(d, (!full).then_some(news))?;
        lines.extend(parts.line);
        lines.extend(parts.tiers);
        if full && news.commit_changed {
            lines.extend(self.commit.clone())
        }
        lines.extend(holds.cloned());
        if let Some(q) = news.saw_edit {
            lines.push(saw(
                q,
                self.no_tests_at_edit,
                news.own.is_some_and(|o| o.owed == 0),
                d.command,
            ))
        }
        lines.extend(notice.cloned());
        Ok(js::join(&lines, "\n"))
    }
}
