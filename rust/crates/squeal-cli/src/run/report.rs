use super::{selection::Selection, *};
impl Plan {
    pub fn head(&self) -> String {
        format!(
            "Changes since {} (merge base of {} and HEAD): {}",
            self.args.merge.chars().take(12).collect::<String>(),
            self.args.base.as_deref().unwrap_or_default(),
            plural(self.args.paths.len(), "changed path")
        )
    }
    pub fn json(&self, io: &mut Io<'_>, fields: Value) {
        let mut json = object! {
            "group"=>&self.args.name,
            "kind"=>if self.lint.is_some() {"lint"} else {"test"},
            "ref"=>self.args.base.as_deref(), "mergeBase"=>&self.args.merge,
            "changedPaths"=>self.args.paths.clone(), "wholeGroup"=>false
        };
        if let (Value::Object(o), Value::Object(fields)) = (&mut json, fields) {
            for (k, v) in fields.iter() {
                o.insert(k.clone(), v.clone());
            }
        }
        let _ = writeln!(io.stdout, "{}", squeal_json::to_string_pretty(&json));
    }
    fn note(&self, s: &Selection) -> String {
        let name = &self.args.name;
        let command = &self.command;
        let n = s.omitted;
        if n == 0 {
            format!(
                "A narrow run: group {name} is not current as a whole; `{command} run {name}` or CI runs it."
            )
        } else {
            let (reads, was, waits) = if n == 1 {
                ("reads", "was", "it waits")
            } else {
                ("read", "were", "they wait")
            };
            format!(
                "{} of group {name} {reads} these paths and {was} not run here; {waits} for `{command} run {name}` or CI.",
                plural(n, "other test file")
            )
        }
    }
    fn when(&self) -> String {
        if self.after.is_empty() {
            "now".into()
        } else {
            format!(
                "once {} {} nothing pending",
                and(&self.after),
                if self.after.len() == 1 { "has" } else { "have" }
            )
        }
    }
    fn narrow_text(&self, s: &Selection) -> String {
        let name = &self.args.name;
        let n = s.files.len();
        let queued = s.queued(self);
        let current = n - queued;
        let what = if n == 0 {
            "no test file of it.".into()
        } else if queued == 0 {
            format!(
                "{}, {}current; none runs again.",
                plural(n, "test file"),
                if n == 1 { "" } else { "all " }
            )
        } else {
            let known = if current > 0 {
                format!("{current} current, ")
            } else {
                String::new()
            };
            format!(
                "{}; {known}{queued} queued, which run {}.",
                plural(n, "test file"),
                self.when()
            )
        };
        let mut lines = Vec::new();
        if self.args.base.is_some() {
            lines.push(format!("{}.", self.head()));
        }
        lines.push(format!(
            "Group {name} at revision {}: these paths select {what}",
            s.revision
        ));
        if s.omitted > 0 {
            lines.push(self.note(s))
        }
        for other in &s.others {
            let paths = other["paths"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" ");
            let group = other["group"].as_str().unwrap();
            let count = other["files"].as_i64().unwrap() as usize;
            lines.push(format!(
                "Group {group} has {} these paths select: `{} run {group} {paths}` runs {}.",
                plural(count, "test file"),
                self.command,
                if count == 1 { "it" } else { "them" }
            ));
        }
        if !s.unmatched.is_empty() {
            lines.push(format!("{}.", s.unmatched_text()));
        }
        lines.join("\n")
    }
    pub fn report(
        &self,
        io: &mut Io<'_>,
        s: &Selection,
        verdict: Option<(String, u8)>,
        sample: Option<&Value>,
        live: &Live,
    ) -> io::Result<u8> {
        let n = s.files.len();
        let queued = s.queued(self);
        let revision = s.revision;
        let name = &self.args.name;
        let narrow = !self.args.paths.is_empty();
        let (subject, line) = match self.args.mode {
            Mode::Group if narrow => (
                format!("Selected test files of group {name}"),
                self.narrow_text(s),
            ),
            Mode::Group => (
                format!("Group {name}"),
                if queued == 0 {
                    format!(
                        "No test files of group {name} to run at revision {revision}: the group has none or all are current."
                    )
                } else {
                    format!(
                        "Group {name} requested at revision {revision}: {} queued; they run {}.",
                        plural(queued, "test file"),
                        self.when()
                    )
                },
            ),
            Mode::Slow => (
                "Slow tier".into(),
                if queued == 0 {
                    format!(
                        "No slow files to run at revision {revision}: none are declared in squeal.config.json or all are current."
                    )
                } else {
                    format!(
                        "Slow tier requested at revision {revision}: {} queued; they run once no fast work is pending.",
                        plural(queued, "slow file")
                    )
                },
            ),
            Mode::All | Mode::Fast => {
                let lane = if self.args.mode == Mode::Fast {
                    " (the fast lane only, not a full-suite checkpoint: slow test files are not in it)"
                } else {
                    ""
                };
                // This id labels the CLI request, not the revision (several
                // forced requests can run against the same snapshot).
                let title = format!("Checkpoint {}{lane}", squeal_ci::parts::uuid()?);
                let line = format!(
                    "{title} started at revision {revision}: {} to run, {} already current",
                    plural(queued, "test file"),
                    n - queued
                );
                (title, line)
            }
        };
        let code = verdict.as_ref().map_or(0, |v| v.1);
        let verdict = verdict.map(|(why, code)| {
            let prefix = if code != 3 {
                ""
            } else if narrow {
                "have no verdict: "
            } else {
                "has no verdict: "
            };
            format!("{subject} {prefix}{why}")
        });
        if self.args.json {
            let selected = s
                .files
                .iter()
                .map(|f| {
                    let initial = if f.initial { "current" } else { "queued" };
                    let mut row = object! {
                        "path"=>&f.file.path, "project"=>&f.file.project, "initialState"=>initial
                    };
                    if self.args.wait.is_some()
                        && let Value::Object(o) = &mut row
                    {
                        let source = if f.initial { "store" } else { "run" };
                        o.insert("verdict", f.result);
                        o.insert(
                            "from",
                            matches!(f.result, "passed" | "failed").then_some(source),
                        );
                    }
                    row
                })
                .collect::<Vec<_>>();
            let verdict = verdict
                .filter(|_| n > 0)
                .map(|line| object! {"line"=>line,"code"=>i64::from(code)});
            self.json(
                io,
                object! {
                    "revision"=>revision, "selected"=>selected,
                    "initialCurrent"=>(n-queued) as i64, "queued"=>queued as i64,
                    "omitted"=>s.omitted as i64, "others"=>s.others.clone(),
                    "unmatched"=>s.unmatched.clone(), "verdict"=>verdict,
                    "code"=>i64::from(code), "note"=>self.note(s)
                },
            );
        } else {
            let status = sample
                .map(|sample| {
                    confirmed_status(
                        revision,
                        sample,
                        |s| crate::status_wait::warmup_text(io, s),
                        || live.checkpoint(None, false),
                    )
                })
                .transpose()?;
            if let Some(verdict) = verdict {
                writeln!(io.stdout, "{verdict}")?;
            }
            writeln!(io.stdout, "{line}")?;
            if let Some(text) = status {
                writeln!(io.stdout, "\n{text}")?;
            }
        }
        Ok(code)
    }
}

/// The registration that returned the verdict must still own the cut after
/// reading SQL. Never fall back to the legacy pathless heartbeat here.
fn confirmed_status(
    revision: i64,
    sample: &Value,
    render: impl FnOnce(&Value) -> Option<String>,
    confirm: impl FnOnce() -> io::Result<Value>,
) -> io::Result<String> {
    let changed =
        || io::Error::other("the daemon could not confirm status at the requested revision");
    if sample["revision"] != revision || sample["heartbeat"].as_i64().is_none() {
        return Err(changed());
    }
    let text = render(sample).ok_or_else(changed)?;
    let after = confirm()?;
    if after["heartbeat"].as_i64().is_none() || !crate::status_wait::same_cut(sample, &after) {
        return Err(changed());
    }
    Ok(text)
}

#[test]
fn lost_registration_discards_the_buffered_live_report() {
    let sample = object! {"revision"=>1, "heartbeat"=>100};
    let result = confirmed_status(
        1,
        &sample,
        |_| Some("alive".into()),
        || Err(io::ErrorKind::NotFound.into()),
    );
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound);
}
