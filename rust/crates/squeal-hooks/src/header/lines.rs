use super::{Display, Header, InvalidTime, J, RenderError, registration::Form};
use squeal_json::{Value, array, to_string};
use squeal_text::{
    daemon::Daemon,
    detail::checks::unconfirmed_text,
    group::group_tier_lines,
    js,
    js::num,
    slow::slow_tier_text,
    views::Lane,
    words::plural,
    work::{
        feed_late::{DelayFields, delays_text, late_of},
        holds::hold_line,
    },
};

#[derive(Clone, Copy, Default)]
pub struct News<'a> {
    pub counts_owed: bool,
    pub slow_changed: bool,
    pub groups_changed: &'a [J],
    pub commit_changed: bool,
    /// At least so many tests that edits reach are not listed since. Then there
    /// is no `own` count, and this stands in its place (032-1076).
    pub open: usize,
    pub own: Option<Own>,
    pub saw_edit: Option<usize>,
    pub late: Option<LateKind>,
    pub caught_up: bool,
}

impl News<'_> {
    pub(super) fn needs_proof(self) -> bool {
        self.own.is_some() || self.caught_up || self.saw_edit.is_some() || self.late.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LateKind {
    Unread,
    Unlisted,
    Owed,
}

#[derive(Clone, Copy)]
pub struct Own {
    pub files: usize,
    pub owed: usize,
    pub unknown: usize,
    pub since: Option<i64>,
}

impl Own {
    pub fn count(self) -> String {
        let span = match self.since {
            None => String::new(),
            Some(0) => " since this session began".into(),
            Some(n) => format!(" since revision {n}"),
        };
        let affected = format!(
            "the {} your edits{span} affect",
            plural(self.files as f64, "test file")
        );
        if self.owed == 0 {
            return format!(
                "{affected} {}",
                if self.files == 1 {
                    "has run"
                } else {
                    "have all run"
                }
            );
        }
        let which = if self.owed == self.files {
            String::new()
        } else {
            format!("{} of ", self.owed)
        };
        format!(
            "{which}{affected} {} not run",
            if self.owed == 1 { "has" } else { "have" }
        )
    }
}

fn still_open(files: usize) -> String {
    let verb = if files == 1 { "is" } else { "are" };
    let files = plural(files as f64, "test file");
    format!("at least {files} that recent edits affect {verb} still to be checked.")
}

pub struct Parts {
    pub line: Option<J>,
    pub tiers: Vec<J>,
    pub shows_own: bool,
}

impl Header {
    pub fn current_files(&self, c: &J) -> Option<J> {
        self.counted_files(c).map(|line| self.with_failed(line))
    }
    /// The counts never cover the files of a runner that cannot list.
    pub(super) fn with_failed(&self, line: J) -> J {
        match &self.failed {
            Some(why) if !self.settings_held() => {
                js![line, " Some test files are unknown: ", why, "."]
            }
            _ => line,
        }
    }

    fn counted_files(&self, c: &J) -> Option<J> {
        let f = self.counts.filter(|_| self.listed)?;
        let total = f.current + f.pending + f.stale + f.unknown;
        if total == 0. {
            return Some("the daemon listed no test files.".into());
        }
        let verb = if f.current == 1. || total == 1. {
            "is"
        } else {
            "are"
        };
        // No count is a pass while import lists are open (032-1425).
        let open = (self.unconfirmed > 0.).then(|| unconfirmed_text(self.unconfirmed, false, c));
        let files = match &open {
            Some(_) if verb == "is" => format!("{} has a result", plural(total, "test file")),
            Some(_) => format!("{} have a result", plural(total, "test file")),
            None => format!(
                "{} {verb} current (run on the files as they are now)",
                plural(total, "test file")
            ),
        };
        let open = open.map_or_else(J::new, |open| js![open, "; "]);
        if f.current < total {
            return Some(js![
                open,
                num(f.current),
                " of ",
                files,
                ", and `",
                c,
                " status` counts the rest."
            ]);
        }
        let all = matches!(&self.daemon,Some(Daemon::Alive(a)) if a.late.is_none())
            && !self.pending
            && !self.awaiting
            && self.failed.is_none()
            && self.unconfirmed == 0.;
        Some(js![open, if all { "all " } else { "" }, files, "."])
    }

    pub fn may_say_late(&self) -> bool {
        self.listed
            && !self.no_tests_at_edit
            && !self.worktree_held()
            && matches!(&self.daemon, Some(Daemon::Alive(a)) if a.stopping.is_none())
    }

    fn revision_text(&self) -> J {
        let mut line = js!["Revision ", self.revision()];
        if !self.changed.is_empty() {
            let paths: Vec<_> = self
                .changed
                .iter()
                .take(3)
                .map(|p| {
                    if self.ignored.contains(p) {
                        js!["git-ignored ", p]
                    } else {
                        p.clone()
                    }
                })
                .collect();
            line.push_js(&js![" (changed ", js::join(&paths, ", ")]);
            let changed = self.changed.len() + self.changed_more;
            if changed > 3 {
                line.push_str(&format!(" and {} more", changed - 3))
            }
            line.push_str(")");
        }
        line
    }

    fn line(
        &self,
        d: &Display,
        news: Option<News>,
        recorded_failures: bool,
    ) -> Result<Option<J>, InvalidTime> {
        let c = d.command;
        let rev = self.revision_text();
        let mut rest = J::new();
        if self.listed {
            if self.dormant {
                rest = match &self.lease {
                    Some(x) => js![
                        " The remote is dormant, waiting for a lease (",
                        x,
                        "); runs start once one is free."
                    ],
                    None => js![
                        " The remote is dormant: `",
                        c,
                        " run` or a code edit starts it."
                    ],
                };
            }
            let carries = news
                .is_some_and(|n| n.late.is_some() || n.own.is_some_and(|o| o.owed > 0))
                && self.may_say_late();
            let feed = self.daemon.as_ref().filter(|a| a.stopping().is_none());
            let fields = DelayFields {
                revision: self.tiers.revision,
                runner_part_pending: Some(self.pending),
                listing_runners: self.runners.as_deref(),
            };
            if !carries && let Some(delay) = delays_text(fields, late_of(feed), c) {
                rest.push_js(&js![" ", delay])
            }
        }
        rest.push_js(&self.daemon_text(c, recorded_failures)?);
        if let Some(n) = news {
            if !self.listed {
                return Ok(Some(js![rev, ": ", rest]));
            }
            if n.counts_owed {
                let files = self
                    .current_files(c)
                    .map_or_else(|| J::from("."), |x| js![": ", x]);
                return Ok(Some(js![rev, files, rest]));
            }
            let Some(o) = n.own else {
                if n.open > 0 {
                    return Ok(Some(js![rev, ": ", still_open(n.open), rest]));
                }
                return Ok(Some(js![rev, ".", rest]));
            };
            let counted = n.caught_up
                || (o.unknown == 0
                    && (n.late == Some(LateKind::Owed)
                        || (n.saw_edit.is_some() && o.owed == o.files)));
            if !counted {
                let unknown = if o.unknown == 0 {
                    String::new()
                } else {
                    format!("; {} with no result (unknown)", o.unknown)
                };
                return Ok(Some(js![rev, ": ", o.count(), unknown, ".", rest]));
            }
        } else {
            for hold in &self.holds {
                rest.push_js(&js![" ", hold_line(hold, c, d.zone)])
            }
            if !self.listed {
                return Ok(Some(js![rev, ": ", rest]));
            }
        }
        Ok(if !rest.is_empty() {
            Some(js![rev, ":", rest])
        } else if !self.changed.is_empty() {
            Some(js![rev, "."])
        } else {
            None
        })
    }

    /// None selects the full registration/Stop form. News omits unchanged tiers.
    pub fn parts(&self, d: &Display, news: Option<News>) -> Result<Parts, RenderError> {
        self.parts_with_results(d, news, false, Form::Full)
    }

    pub(super) fn parts_with_results(
        &self,
        d: &Display,
        news: Option<News>,
        recorded_failures: bool,
        form: Form,
    ) -> Result<Parts, RenderError> {
        if !self.fresh && news.is_some_and(News::needs_proof) {
            return Err(RenderError::NeedsFreshProof);
        }
        let mut tiers = vec![];
        if news.is_none_or(|n| n.slow_changed)
            && self
                .tiers
                .slow_tier
                .as_ref()
                .is_some_and(|t| t.lane.test_files != 0.)
        {
            tiers.extend(slow_tier_text(&self.tiers, d.command, d.zone));
        }
        if matches!(form, Form::Compact | Form::Brief) {
            tiers.extend(self.compact_groups(d, form == Form::Brief));
        } else {
            tiers.extend(group_tier_lines(
                &self.tiers,
                d.command,
                news.map(|n| n.groups_changed),
                d.zone,
            ));
        }
        if news.is_some_and(|n| n.commit_changed) {
            tiers.extend(self.commit.clone())
        }
        Ok(Parts {
            line: self.line(d, news, recorded_failures)?,
            tiers,
            shows_own: self.listed && news.is_some_and(|n| !n.counts_owed),
        })
    }

    pub fn slow_mark(&self) -> Option<String> {
        let l = &self.tiers.slow_tier.as_ref()?.lane;
        Some(to_string(&array![
            l.test_files,
            l.current,
            l.pending,
            l.not_run,
            l.current_at,
            l.current_up_to
        ]))
    }

    pub fn group_mark(&self) -> Option<String> {
        Some(to_string(&Value::Array(
            self.tiers
                .group_tiers
                .as_ref()?
                .iter()
                .map(|g| array![&g.name, group_kind(&g.lane, g.requested)])
                .collect(),
        )))
    }
}

pub fn group_kind(l: &Lane, requested: Option<f64>) -> &'static str {
    if l.current >= l.test_files {
        "current"
    } else if l.pending == 0. {
        "not run"
    } else if requested.unwrap_or_default() > 0. {
        "queued"
    } else {
        "waiting"
    }
}
