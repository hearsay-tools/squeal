//! One coverage step over current closure inputs. Compute all joins before the
//! atomic state/evidence/summary update. No database lock surrounds a caller.
use super::{Loader, judge::judge, loaders::Cache};
use crate::store::{COVERAGE_RECORD_VERSION, Measure, Store};
use rusqlite::Result;
use squeal_json::{JsString, Object, Value, object, parse, to_string};
use squeal_keys::js::sort_utf16;

use std::collections::{HashMap, HashSet};

pub(super) const MEASURES: [Measure; 2] = [Measure::Crap, Measure::Uncovered];
#[derive(Default, Debug)]
pub struct StepReport {
    pub judged: usize,
    pub transitions: usize,
    pub counting: bool,
}
/// A caller resolves closures and main-store result keys before handing them
/// to this step, including pending and unsupported loaders. An unlisted test
/// set is not evidence that no test loads a source.
pub struct Step<'a> {
    pub worktree: &'a str,
    pub revision: i64,
    pub at: i64,
    pub threshold: f64,
    pub listed: bool,
    pub loaders: HashMap<&'a str, Vec<Loader<'a>>>,
    pub without_imports: i64,
    pub reseed: bool,
    pub crap: bool,
    pub uncovered: bool,
    pub exclude: Vec<JsString>,
    pub children: bool,
}
pub(super) fn meta(db: &Store, key: &str) -> Result<Value> {
    Ok(db
        .meta(key)?
        .and_then(|s| parse(&s).ok())
        .unwrap_or(Value::Null))
}
fn brought(db: &Store, w: &str, summary: &Value) -> Result<HashMap<String, i64>> {
    let mut result = HashMap::new();
    if let Some(obj) = summary["brought"].as_object() {
        for (p, v) in obj.iter() {
            if let (Some(k), Some(n)) = (p.as_str(), v.as_i64()) {
                result.insert(k.to_owned(), n);
            }
        }
    }
    for pair in meta(db, &format!("pulled:{w}"))?
        .as_array()
        .into_iter()
        .flatten()
    {
        if let (Some(path), Some(rev)) = (pair[0].as_str(), pair[1].as_i64()) {
            let was = result.entry(path.into()).or_insert(0);
            *was = rev.max(*was);
        }
    }
    Ok(result)
}
impl<'a> Step<'a> {
    pub fn new(worktree: &'a str, revision: i64, at: i64, threshold: f64) -> Self {
        Self {
            worktree,
            revision,
            at,
            threshold,
            listed: true,
            loaders: HashMap::new(),
            without_imports: 0,
            reseed: false,
            crap: true,
            uncovered: true,
            exclude: Vec::new(),
            children: false,
        }
    }
    pub(super) fn enabled(&self, m: Measure) -> bool {
        match m {
            Measure::Crap => self.crap,
            Measure::Uncovered => self.uncovered,
            _ => false,
        }
    }
    pub fn run(&self, db: &Store) -> Result<StepReport> {
        let w = self.worktree;
        let key = format!("coverage:{w}");
        let mut summary = meta(db, &key)?;
        if summary["v"] != 1
            || summary["since"].as_i64().is_none()
            || summary["files"].as_object().is_none()
        {
            summary = Value::Null;
        }
        let mut reseed = self.reseed;
        let files = self.apply_checks(db, &mut summary, &mut reseed)?;
        if !self.crap && !self.uncovered {
            return Ok(StepReport::default());
        }
        let start = summary["provider"] != COVERAGE_RECORD_VERSION;
        if (start || reseed) && !self.seed(db, &files, start, !summary.is_null() && start)? {
            return Ok(StepReport {
                counting: true,
                ..Default::default()
            });
        }
        let mut cache = Cache::default();
        let mut report = StepReport::default();
        let mut next = Object::new();
        let mut quiet = Vec::new();
        let mut updates = Vec::new();
        let prior_quiet: HashSet<_> = summary["quiet"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let brought = brought(db, w, &summary)?;
        let mut pending = Object::new();
        for file in &files {
            let path = file.path.as_str();
            let before = &summary["files"][path];
            let q = reseed || prior_quiet.contains(path);
            let mut e = cache.evidence(db, self, file, before, start, q)?;
            let git = brought.get(path).copied();
            if e.early() {
                if q {
                    quiet.push(path);
                }
                if let Some(rev) = git {
                    pending.insert(path, rev);
                }
            }
            if !e.unchanged {
                if let Some(count) = db.count(file)? {
                    let update = judge(db, self, file, &count, &e, q, git.unwrap_or(-1))?;
                    if e.early() && (update.judged || update.reused) {
                        e.summary.insert("early", e.signature);
                    }
                    report.judged += usize::from(update.judged);
                    report.transitions += update.transitions.len();
                    updates.push((path, update));
                } else if !e.early() {
                    continue;
                }
            }
            next.insert(path, e.summary);
        }
        let mut out = Object::new();
        out.insert("v", 1_i64);
        out.insert(
            "since",
            if start {
                self.revision
            } else {
                summary["since"].as_i64().unwrap_or(self.revision)
            },
        );
        out.insert("provider", COVERAGE_RECORD_VERSION);
        let stale: Vec<_> = summary["files"]
            .as_object()
            .into_iter()
            .flat_map(|o| o.iter())
            .filter_map(|(k, _)| k.as_str())
            .filter(|p| next.get(p).is_none())
            .collect();
        out.insert("files", next);
        if !quiet.is_empty() {
            sort_utf16(&mut quiet);
            out.insert("quiet", quiet);
        }
        if self.without_imports > 0 {
            out.insert("withoutImports", self.without_imports);
        }
        out.insert("threshold", self.threshold);
        if !pending.is_empty() {
            out.insert("brought", pending);
        }
        if !self.crap || !self.uncovered {
            out.insert(
                "checks",
                MEASURES
                    .into_iter()
                    .filter(|&m| self.enabled(m))
                    .map(Measure::as_str)
                    .collect::<Vec<_>>(),
            );
        }
        if !self.exclude.is_empty() {
            out.insert("exclude", &self.exclude);
        }
        if self.children {
            out.insert("children", true);
        }
        let written = to_string(&out.into());
        db.write(|_| {
            for (path, update) in updates {
                update.apply(db, self, path)?;
            }
            for path in stale {
                db.set_meta(&format!("{key}:{path}"), None)?;
            }
            if !start
                && self.crap
                && !summary["threshold"].is_null()
                && to_string(&summary["threshold"]) != squeal_json::number(self.threshold)
            {
                let record =
                    object! {"revision"=>self.revision,"at"=>self.at,"threshold"=>self.threshold};
                db.set_meta(&format!("crapRecount:{w}"), Some(&to_string(&record)))?;
            }
            if written != to_string(&summary) {
                db.set_meta(&key, Some(&written))?;
            }
            Ok(())
        })?;
        Ok(report)
    }
}
