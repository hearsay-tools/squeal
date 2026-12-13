//! Evidence only from the last judged file and explicitly supplied loader counts.
use super::{
    Data, HashMap, Record, Result, State, Value,
    delta::{Entry, Kind},
    json, number, plural,
};
use rusqlite::OptionalExtension;

#[derive(Default)]
pub(super) struct Evidence {
    complexity: Option<i64>,
    children: bool,
    lines: i64,
    covered: i64,
    tests: usize,
    first: Vec<String>,
    loaders: usize,
    processes: bool,
    crap: Option<f64>,
}

fn score(value: Option<f64>) -> String {
    let Some(x) = value else {
        return "unknown".into();
    };
    if x.fract() == 0. {
        return number(x);
    }
    // JS toFixed(1) rounds decimal ties away from zero, unlike Rust's formatter.
    if x.fract().abs() == 0.25 {
        return format!("{:.0}.3", x.trunc());
    }
    format!("{x:.1}")
}
fn shows(group: &[&Entry<'_>], m: &str) -> bool {
    group
        .iter()
        .any(|e| e.state.measure == m && e.kind != Kind::Removed)
}

impl Evidence {
    pub fn read(
        data: &Data<'_>,
        s: &State,
        counted: &Value,
        loaders: Option<&HashMap<String, usize>>,
    ) -> Result<Self> {
        let mut e = Self::default();
        let file = json(data.db, &format!("coverage:{}:{}", data.wt, s.path))?;
        let functions = &file["functions"];
        let key = format!("{}\0{}", s.name, s.occurrence);
        if let Some(row) = functions[key.as_str()].as_array()
            && row.len() >= 3
            && !counted.is_null()
        {
            e.complexity = counted["complexity"].as_i64();
            e.children = data.children;
            e.lines = row[0].as_i64().unwrap_or_default();
            e.covered = row[1].as_i64().unwrap_or_default();
            e.tests = row[2].as_i64().unwrap_or_default() as usize;
            e.first = row
                .iter()
                .skip(3)
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
        }
        if let Some(loaders) = loaders {
            e.loaders = loaders.get(&s.path).copied().unwrap_or_default();
            e.processes = e.loaders != 0
                && functions
                    .as_object()
                    .is_some_and(|obj| !obj.is_empty() && obj.iter().all(|(_, v)| v[2] == 0));
            if e.complexity.is_some() && s.measure == "uncovered" {
                e.crap = data
                    .db
                    .query_row(
                        "SELECT value FROM states WHERE worktree_id=? AND check_id=?
                     AND measure='crap' AND outcome IN ('pass','fail')",
                        (data.wt, s.id),
                        |r| r.get(0),
                    )
                    .optional()?
                    .flatten();
            }
        }
        Ok(e)
    }
    fn files(&self) -> String {
        let mut files = self.first.join(", ");
        if self.tests > self.first.len() {
            files.push_str(&format!(
                " and {}",
                plural(self.tests - self.first.len(), "more test file")
            ));
        }
        files
    }
    fn ran(&self) -> String {
        let mut who = if self.tests == 0 {
            "a test".into()
        } else {
            self.files()
        };
        who.push_str(if self.tests <= 1 {
            " runs it"
        } else {
            " run it"
        });
        if !self.children {
            who.push_str(if self.tests <= 1 {
                " in its own thread"
            } else {
                " in their own threads"
            });
        }
        who
    }
    fn not_run(&self, after: &str) -> String {
        let why = if self.children {
            "no test runs it, in the test's own thread or in a process or thread the test starts"
        } else {
            "no test runs it in the test's own thread"
        };
        let mut text = format!("{why}{after}");
        if self.loaders > 0 {
            text.push_str(&format!(
                "; {} {} this file",
                plural(self.loaders, "test file"),
                if self.loaders == 1 { "loads" } else { "load" }
            ));
        }
        text
    }
    fn limit(&self) -> &'static str {
        if self.children {
            "Squeal counts what the processes and threads a test starts run as a lower bound: a process that is killed, outlives its test file or gets an environment without NODE_V8_COVERAGE is not counted."
        } else {
            "Squeal does not measure worker threads or child processes."
        }
    }
    fn why(&self, group: &[&Entry<'_>], after: &str, next: &mut Record) -> String {
        let mut text = self.not_run(after);
        let mut parts = vec![];
        if let Some(cc) = self.complexity
            && !shows(group, "complexity")
            && !group
                .iter()
                .any(|e| e.state.measure == "crap" && e.state.failing())
        {
            parts.push(format!("complexity {cc}"));
        }
        if self.crap.is_some() && !shows(group, "crap") {
            parts.push(format!("CRAP {}", score(self.crap)));
        }
        if !parts.is_empty() {
            text.push_str(&format!(" ({})", parts.join(", ")));
        }
        if !self.processes {
            return format!("{text}. {}", self.limit());
        }
        let subject = if self.loaders == 1 {
            "The test file may run it in a"
        } else {
            "They may run it in a"
        };
        let verb = if self.loaders == 1 {
            "it starts"
        } else {
            "they start"
        };
        if self.children {
            text.push_str(&format!(". {subject} process {verb} that Squeal misses: one that is killed, outlives its test file or gets an environment without NODE_V8_COVERAGE."));
        } else {
            text.push_str(&format!(
                ". {subject} worker thread or a process {verb}, which Squeal does not measure."
            ));
        }
        if next.marks.insert("excludeTold", "true".into()).is_none() {
            text.push_str(
                " To stop checking such files, add them to coverage.exclude in squeal.config.json.",
            );
        }
        text
    }
    fn crap_evidence(&self, group: &[&Entry<'_>]) -> String {
        let Some(cc) = self.complexity else {
            return String::new();
        };
        let mut parts = Vec::new();
        if !shows(group, "complexity") {
            parts.push(format!("complexity {cc}"));
        }
        let why = self.tests == 0 && !shows(group, "uncovered");
        if self.tests > 0 {
            let share = if self.lines == 0 {
                "it has no line that runs".into()
            } else {
                format!(
                    "{}% of its lines ran",
                    (self.covered as f64 / self.lines as f64 * 100.).round()
                )
            };
            parts.push(format!("{share} in {}", self.files()));
        } else if why {
            parts.push(self.not_run(""));
        }
        if parts.is_empty() {
            return String::new();
        }
        let mut text = format!(" ({})", parts.join("; "));
        if why {
            text.push_str(&format!(". {}", self.limit()));
        }
        text
    }
    pub fn line(
        &self,
        e: &Entry<'_>,
        group: &[&Entry<'_>],
        at: Option<&str>,
        cmd: &str,
        next: &mut Record,
    ) -> String {
        let s = e.state;
        let untested = s.measure == "uncovered";
        let label = if untested { "untested" } else { "CRAP" };
        let name = at.map(|n| format!("{n}: ")).unwrap_or_default();
        let value = score(s.value);
        let t = s.threshold.map(number).unwrap_or_else(|| "null".into());
        if e.kind == Kind::Removed {
            return format!(
                "RESOLVED {label}: {}no longer in the code",
                at.map(|n| format!("{n} is ")).unwrap_or_default()
            );
        }
        if e.kind == Kind::Pass {
            let what = if untested {
                self.ran()
            } else {
                format!("{value}, at or under {t}")
            };
            return format!("PASS {label}: {name}{what}");
        }
        let before = e.kind == Kind::Edited;
        let what = if untested {
            let after = if before {
                " after the edit, nor did one before it"
            } else if e.still() {
                " after the edit"
            } else {
                ""
            };
            self.why(group, after, next)
        } else {
            let edit = if e.still() { " after the edit" } else { "" };
            let over = if before {
                format!("; it was already over {t} before it")
            } else {
                format!(", over {t}")
            };
            format!("{value}{edit}{over}{}", self.crap_evidence(group))
        };
        if !e.still() {
            return format!("FAIL {label}: {name}{what}");
        }
        let until = if !untested {
            format!("it is at or under {t}")
        } else if self.children {
            "a test runs it".into()
        } else {
            "a test runs it in its own thread".into()
        };
        let shows = if untested { "its coverage" } else { "its CRAP" };
        let join = if what.ends_with('.') { " " } else { "; " };
        format!(
            "STILL FAIL {label}: {name}{what}{join}Squeal stays quiet about it until {until}, and {cmd} code {} shows {shows}.",
            s.path
        )
    }
}
