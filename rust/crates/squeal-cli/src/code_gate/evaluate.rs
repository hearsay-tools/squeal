//! 020 D5-D8: join coverage over all functions before selecting changed ones.
use super::{
    collect::Collection,
    exceptions::Judgement,
    inventory::{Counted, Inventory, matcher},
    number, set, text,
};
use squeal_code_pass::crap::{Joined, join_coverage, score};
use squeal_json::{Value, object};
use squeal_keys::js::sorted_unique;

#[derive(Default)]
struct Measures {
    expected: Vec<String>,
    measured: Vec<String>,
    left: Vec<String>,
    missing: Option<&'static str>,
    skipped: bool,
    joined: Vec<Joined>,
}
impl Measures {
    fn of(file: &Counted, c: &Collection) -> Self {
        let mut m = Self::default();
        let mut sources = vec![];
        for f in &c.files {
            let loads = f.loads.as_ref().map(|p| p.contains(&file.path));
            if f.left {
                if f.path == file.path || loads != Some(false) {
                    m.left.push(f.path.clone())
                }
                continue;
            }
            let missing = if let Some(r) = &f.ev.record {
                let src = r.sources.iter().find(|s| s.path == file.path);
                if r.unread.contains(&file.path) || src.is_some_and(|s| s.blob != file.head.blob) {
                    Some("no-record")
                } else if src.is_none() && loads != Some(true) {
                    continue;
                } else {
                    sources.extend(src);
                    None
                }
            } else if loads == Some(false) {
                continue;
            } else {
                Some(match f.ev.why.as_deref() {
                    Some("not-prepared") => "not-prepared",
                    Some("in-container") => "in-container",
                    _ if f.ev.done() => "no-record",
                    _ => "not-finished",
                })
            };
            m.expected.push(f.path.clone());
            m.skipped |= f.ev.skipped;
            if missing.is_none() {
                m.measured.push(f.path.clone())
            } else if m.missing.is_none() || m.missing == Some("no-record") {
                m.missing = missing
            }
        }
        if !m.measured.is_empty() {
            m.joined = join_coverage(&file.head.functions, &sources, m.missing.is_some())
        }
        m.left = sorted_unique(m.left);
        m.expected = sorted_unique(m.expected);
        m.measured = sorted_unique(m.measured);
        m
    }
    fn completeness(&self, score: Option<f64>, failed: bool) -> Option<&'static str> {
        if self.expected.is_empty() {
            Some(if self.left.is_empty() {
                "no-loader"
            } else {
                "left-out"
            })
        } else if self.missing.is_some() {
            self.missing
        } else if score.is_none() {
            Some("not-joined")
        } else if failed {
            Some("test-failed")
        } else if self.skipped {
            Some("skipped")
        } else {
            None
        }
    }
}
pub fn evaluate(inv: &Inventory, c: &Collection, entries: &[Value]) -> Result<Vec<Value>, String> {
    let excluded = matcher(&inv.policy["coverageExclude"])?;
    let cc_limit = number(&inv.policy["complexityThreshold"]);
    let crap_limit = number(&inv.policy["crapThreshold"]);
    let failed = c
        .files
        .iter()
        .filter(|f| !f.left && !f.ev.failures.is_empty())
        .collect::<Vec<_>>();
    let mut rows = vec![];
    for file in &inv.counted {
        let skip = excluded.matches(&file.path);
        let measures = if skip {
            Measures::default()
        } else {
            Measures::of(file, c)
        };
        for &(i, before) in &file.changed {
            let f = &file.head.functions[i];
            let cc = f.complexity as f64;
            let invalid = file
                .head
                .errors
                .iter()
                .any(|e| e.start_line <= f.range.end_line && f.range.start_line <= e.end_line);
            let m = if invalid {
                &Measures::default()
            } else {
                &measures
            };
            let joined = m.joined.get(i).filter(|j| j.ran.is_some());
            let crap = joined.map(|j| score(cc, j.coverage));
            let under = crap.is_some_and(|n| n <= crap_limit);
            let gap = if invalid {
                Some("not-counted")
            } else if skip {
                None
            } else {
                m.completeness(crap, !failed.is_empty())
            };
            let evidence = if skip && !invalid {
                "skipped"
            } else if gap.is_none() {
                if under { "pass" } else { "violation" }
            } else if under && failed.is_empty() && matches!(gap, Some("no-record" | "skipped")) {
                "pass"
            } else {
                "incomplete"
            };
            let (state, why) = if !invalid && cc > cc_limit {
                ("violation", None)
            } else if evidence == "violation" && !m.left.is_empty() {
                ("incomplete", Some("left-out"))
            } else if evidence == "incomplete" {
                (evidence, gap)
            } else {
                (evidence, None)
            };
            let mut loaders = object! {"expected"=>&m.expected,"measured"=>&m.measured};
            if !m.left.is_empty() {
                set(&mut loaders, "leftOut", &m.left)
            }
            let mut row = object! {
                "path" => &file.path, "qualifiedName" => &f.qualified_name,
                "occurrence" => f.occurrence, "line" => f.range.start_line, "bodyHash" => &f.body_hash,
                "change" => if before.is_some() { "edited" } else { "added" }, "complexity" => f.complexity,
                "coverage" => joined.map(|j|object! {"lines"=>j.lines,"covered"=>j.covered,"share"=>j.coverage}),
                "crap" => crap, "loaders" => loaders, "state" => state, "gap" => why
            };
            Judgement {
                base: &inv.base,
                limit: cc_limit,
                before,
                evidence,
                gap,
            }
            .apply(&mut row, entries);
            if row["gap"] == "test-failed" {
                let tests = failed.iter().map(|f| object! {
                    "path" => &f.path, "tests" => f.failed(), "from" => f.ev.from.unwrap_or("run"),
                    "loader" => m.expected.contains(&f.path)
                }).collect::<Vec<_>>();
                set(&mut row, "failedTests", tests);
            }
            rows.push(row)
        }
    }
    rows.sort_by(|x, y| {
        text(&x["path"])
            .cmp(text(&y["path"]))
            .then(x["line"].as_i64().cmp(&y["line"].as_i64()))
            .then(text(&x["qualifiedName"]).cmp(text(&y["qualifiedName"])))
            .then(x["occurrence"].as_i64().cmp(&y["occurrence"].as_i64()))
    });
    Ok(rows)
}
