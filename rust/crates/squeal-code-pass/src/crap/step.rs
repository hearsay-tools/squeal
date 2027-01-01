//! One coverage step over current closure inputs. Compute all joins before the
//! atomic state/evidence/summary update. No database lock surrounds a caller.
use super::{
    Batch, Loader, Memory, Names, Snapshot,
    evidence::{Evidence, Indexed, Sources},
    judge::{judge, known},
    seed::{Seeds, seed},
    snapshot::Input,
};
use crate::store::{COVERAGE_RECORD_VERSION, CoverageRecord, Measure, Store};
use rusqlite::Result;
use squeal_json::{JsString, Object, Value, object, parse, to_string};
use squeal_keys::js::sort_utf16;

use std::{collections::HashMap, sync::Arc};

pub(super) const MEASURES: [Measure; 2] = [Measure::Crap, Measure::Uncovered];
#[derive(Default, Debug, PartialEq)]
pub struct StepReport {
    pub judged: usize,
    pub transitions: usize,
    pub counting: bool,
    /// When a missing record stops to be one to wait for. Judge again then.
    pub wait: Option<i64>,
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
    pub tests: Vec<Loader<'a>>,
    pub names: Arc<Names>,
    pub without_imports: i64,
    pub reseed: bool,
    pub crap: bool,
    pub uncovered: bool,
    pub exclude: Vec<JsString>,
    pub children: bool,
}
pub(super) fn meta(text: Option<String>) -> Value {
    text.and_then(|s| parse(&s).ok()).unwrap_or(Value::Null)
}
fn brought(pulled: &Value, summary: &Value) -> HashMap<String, i64> {
    let mut result = HashMap::new();
    if let Some(obj) = summary["brought"].as_object() {
        for (p, v) in obj.iter() {
            if let (Some(k), Some(n)) = (p.as_str(), v.as_i64()) {
                result.insert(k.to_owned(), n);
            }
        }
    }
    for pair in pulled.as_array().into_iter().flatten() {
        if let (Some(path), Some(rev)) = (pair[0].as_str(), pair[1].as_i64()) {
            let was = result.entry(path.into()).or_insert(0);
            *was = rev.max(*was);
        }
    }
    result
}
impl<'a> Step<'a> {
    pub fn new(worktree: &'a str, revision: i64, at: i64, threshold: f64) -> Self {
        Self {
            worktree,
            revision,
            at,
            threshold,
            listed: true,
            tests: Vec::new(),
            names: Arc::default(),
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
    pub fn run(&'a self, db: &Store) -> Result<StepReport> {
        self.run_with(&mut Memory::default(), db)
    }
    /// With what earlier steps of this worktree learned.
    pub fn run_with(&'a self, memory: &mut Memory, db: &Store) -> Result<StepReport> {
        let cursor = db.snapshot(|tx| self.read(memory, tx))?;
        let plan = cursor.plan(memory);
        let inputs = db.snapshot(|tx| plan.read(tx))?;
        inputs.compute()?.commit(db)
    }
}
impl Snapshot<'_> {
    /// Decode, join, and prepare all writes after releasing the second snapshot.
    pub fn compute(self) -> Result<Batch> {
        let mut plan = self.plan;
        let step = plan.step;
        let mut batch = Batch::new(step, self.recount);
        batch.report.wait = plan.wait;
        let reseed = plan.checks.reseed;
        batch.switch = plan.checks.finish(step, &mut plan.files);
        if !step.crap && !step.uncovered {
            return Ok(batch);
        }
        let summary = plan.summary;
        let start = summary["provider"] != COVERAGE_RECORD_VERSION;
        // Such a file is still to be counted: no judgement yet, only the whole
        // parts of seeds before it.
        let counting = plan.files.iter().position(|input| {
            let f = &plan.failed[input.file.path.as_str()];
            start
                && input.count.is_none()
                && (f["blob"] != input.file.blob.as_str() || !f["retryAt"].is_null())
        });
        if counting.is_none() {
            batch.work = plan.work;
        }
        let reset = start && !summary.is_null();
        // No reader takes a row before there is a summary, and "unknown" in the
        // place of nothing tells nobody anything later, in any version.
        let judged = |input: &Input| {
            let mut states = input.prior.states.iter();
            states.any(|s| s.measure != Measure::Complexity && known(s))
        };
        let first = summary.is_null() && !plan.files.iter().any(judged);
        let mut seeds = Vec::new();
        let odd: HashMap<_, _> = (plan.odd.into_iter())
            .map(|(test, r)| (test, CoverageRecord::decode(&r.assemble(&self.parts))))
            .collect();
        let odd: HashMap<_, _> = (odd.iter())
            .map(|(&test, record)| (test, record.as_ref().map(Indexed::new)))
            .collect();
        let tests = &plan.tests;
        let mut next = Object::new();
        let mut quiet = Vec::new();
        let brought = brought(&plan.pulled, &summary);
        let mut pending = Object::new();
        // One file at a time: the counts of a whole tree are large.
        for (i, mut input) in plan.files.into_iter().enumerate() {
            input.prior.stored = batch.switch.is_none();
            if i % 32 == 0 {
                batch.stage_seeds(&mut seeds);
            }
            if counting == Some(i) {
                batch.report.counting = true;
                return Ok(batch);
            }
            let count = input.count.take().map(|row| row.judged()).transpose()?;
            let mut own = Seeds::default();
            if let Some(c) = &count
                && (start || reseed)
            {
                own = seed(step, &input.file, c, &mut input.prior, reset, first);
            }
            if counting.is_some() {
                seeds.append(&mut own.left(&[]));
                continue;
            }
            let file = &input.file;
            let path = file.path.as_str();
            let before = &summary["files"][path];
            let q = input.quiet;
            let sources = Sources::read(
                file,
                &input.loads,
                tests,
                &self.parts,
                &odd,
                &mut batch.work.parts,
            );
            let mut e = Evidence::new(input.signature, sources, file, before);
            let git = brought.get(path).copied();
            if e.early() {
                if q {
                    quiet.push(path.to_owned());
                }
                if let Some(rev) = git {
                    pending.insert(path, rev);
                }
            }
            if !e.unchanged {
                if let Some(count) = count {
                    let brought = git.unwrap_or(-1);
                    let mut update = judge(input.prior, step, file, &count, &e, q, brought);
                    if e.early() && (update.judged || update.reused) {
                        e.summary.insert("early", e.signature);
                    }
                    batch.report.judged += usize::from(update.judged);
                    batch.report.transitions += update.transitions.len();
                    seeds.append(&mut own.left(&update.states));
                    if first {
                        seeds.append(&mut update.gaps());
                    }
                    batch.add(path, update);
                } else if !e.early() {
                    continue;
                }
            }
            next.insert(path, e.summary);
        }
        batch.stage_seeds(&mut seeds);
        let mut out = Object::new();
        out.insert("v", 1_i64);
        out.insert(
            "since",
            if start {
                step.revision
            } else {
                summary["since"].as_i64().unwrap_or(step.revision)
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
        if step.without_imports > 0 {
            out.insert("withoutImports", step.without_imports);
        }
        out.insert("threshold", step.threshold);
        if !pending.is_empty() {
            out.insert("brought", pending);
        }
        if !step.crap || !step.uncovered {
            out.insert(
                "checks",
                MEASURES
                    .into_iter()
                    .filter(|&m| step.enabled(m))
                    .map(Measure::as_str)
                    .collect::<Vec<_>>(),
            );
        }
        if !step.exclude.is_empty() {
            out.insert("exclude", &step.exclude);
        }
        if step.children {
            out.insert("children", true);
        }
        let written = to_string(&out.into());
        let w = step.worktree;
        let key = format!("coverage:{w}");
        for path in stale {
            batch.updates.set(format!("{key}:{path}"), None);
        }
        if !start
            && step.crap
            && !summary["threshold"].is_null()
            && to_string(&summary["threshold"]) != squeal_json::number(step.threshold)
        {
            let record =
                object! {"revision"=>step.revision,"at"=>step.at,"threshold"=>step.threshold};
            batch
                .updates
                .set(format!("crapRecount:{w}"), Some(to_string(&record)));
        }
        if written != to_string(&summary) {
            batch.updates.set(key, Some(written));
        }
        Ok(batch)
    }
}
