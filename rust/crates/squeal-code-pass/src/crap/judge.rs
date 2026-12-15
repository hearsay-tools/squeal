//! First observation, changes under the old threshold too, and early recovery.
use super::{Joined, Step, Unknown, join_coverage, loaders::Evidence, score};
use crate::{
    count::FileCount,
    store::{CodeCheck, CodeFile, CodeState, Measure, Outcome, Store, Transition},
};
use rusqlite::Result;
use squeal_json::{Object, Value, object, parse, to_string};
use squeal_keys::js::sorted_unique;
use std::collections::{HashMap, HashSet};

fn evidence(j: &Joined, paths: &[&str]) -> Value {
    let tests = sorted_unique(j.run_by.iter().map(|&i| paths[i].to_owned()));
    let mut a = vec![
        j.lines.into(),
        j.covered.into(),
        Value::from(tests.len() as i64),
    ];
    a.extend(tests.into_iter().take(3).map(Value::from));
    Value::Array(a)
}
fn measures(
    cc: i64,
    j: &Joined,
    threshold: f64,
    e: &Evidence,
) -> [(Measure, Outcome, Option<f64>); 2] {
    let gap = if e.unknown.is_none() && e.pending.is_some() {
        Outcome::Pending
    } else {
        Outcome::Unknown
    };
    let value = j
        .ran
        .filter(|_| e.ready != 0)
        .map(|_| score(cc as f64, j.coverage));
    let crap = match value {
        Some(x) if x <= threshold => Outcome::Pass,
        Some(_) if !e.early() => Outcome::Fail,
        _ => gap,
    };
    let uncovered = match j.ran {
        Some(true) => Outcome::Pass,
        Some(false) if !e.early() => Outcome::Fail,
        _ => gap,
    };
    [
        (Measure::Crap, crap, value),
        (Measure::Uncovered, uncovered, None),
    ]
}
#[derive(Default)]
pub(super) struct Changes {
    pub transitions: Vec<Transition>,
    pub states: Vec<CodeState>,
    pub edits: Vec<(CodeCheck, Measure, i64)>,
    pub evidence: Option<String>,
    pub judged: bool,
    pub reused: bool,
}
impl Changes {
    pub fn apply(&self, db: &Store, step: &Step, path: &str) -> Result<()> {
        let w = step.worktree;
        for s in &self.states {
            db.put_state(w, s)?;
        }
        for t in &self.transitions {
            db.append(w, t)?;
        }
        for (id, m, rev) in &self.edits {
            db.mark_edit(w, id, *m, *rev, step.at)?;
        }
        if let Some(text) = &self.evidence {
            db.set_meta(
                &format!("coverage:{w}:{path}"),
                (!text.is_empty()).then_some(text),
            )?;
        }
        Ok(())
    }
}
pub(super) fn judge(
    db: &Store,
    step: &Step,
    file: &CodeFile,
    count: &FileCount,
    e: &Evidence,
    quiet: bool,
    brought: i64,
) -> Result<Changes> {
    let w = step.worktree;
    let rev = step.revision;
    let mut out = Changes::default();
    let prior = db.states(w, &file.path)?;
    let states: HashMap<_, _> = prior.iter().map(|s| ((&s.check, s.measure), s)).collect();
    let mut spared = HashSet::new();
    let mut functions = Object::new();
    let skipped = e.unknown == Some(Unknown::Skipped);
    if e.early()
        && !e.drop
        && let Some(s) = db.meta(&format!("coverage:{w}:{}", file.path))?
        && let Ok(v) = parse(&s)
        && let Some(old) = v["functions"].as_object()
    {
        functions = old.clone();
    }
    let failing = prior
        .iter()
        .any(|s| s.measure != Measure::Complexity && s.outcome == Outcome::Fail);
    let eligible = e.ready > 0 && (skipped || failing);
    out.reused = e.early() && eligible && e.reuse_early;
    if !e.early() || (eligible && !e.reuse_early) {
        out.judged = true;
        let joined = join_coverage(&count.functions, &e.sources, e.early());
        for (f, j) in count.functions.iter().zip(&joined) {
            let id = CodeCheck {
                path: file.path.clone(),
                qualified_name: f.qualified_name.clone(),
                occurrence: f.occurrence,
            };
            let key = format!("{}\0{}", id.qualified_name, id.occurrence);
            if !e.early() {
                functions.insert(&key, evidence(j, &e.paths));
            }
            if states
                .get(&(&id, Measure::Complexity))
                .is_some_and(|s| s.outcome == Outcome::Unknown)
            {
                continue;
            }
            let edit = db
                .edit(w, &id, Measure::Complexity)?
                .filter(|(rev, _)| !quiet && *rev > brought);
            for (m, outcome, value) in measures(f.complexity, j, step.threshold, e) {
                if !step.enabled(m) {
                    continue;
                }
                let was = states.get(&(&id, m)).copied();
                let judged = matches!(outcome, Outcome::Pass | Outcome::Fail);
                let state = CodeState {
                    check: id.clone(),
                    measure: m,
                    outcome,
                    value: value.filter(|_| judged),
                    threshold: (m == Measure::Crap && judged).then_some(step.threshold),
                    counted_at: rev,
                    blob: file.blob.clone(),
                    changed_at: was
                        .filter(|s| s.outcome == outcome)
                        .map_or(rev, |s| s.changed_at),
                };
                let crossing = Transition::crossing(was, &state, step.at);
                if e.early() {
                    let beside_skip = skipped
                        && outcome == Outcome::Pass
                        && was.is_none_or(|s| {
                            s.outcome != Outcome::Fail && (s.outcome != Outcome::Pass || e.drop)
                        });
                    if !beside_skip && !crossing.as_ref().is_some_and(|t| t.kind == "fail-to-pass")
                    {
                        continue;
                    }
                    functions.insert(&key, evidence(j, &e.paths));
                    spared.insert((id.clone(), m));
                }
                if let Some(t) = crossing
                    && (!quiet || was.is_none())
                {
                    out.transitions.push(t);
                }
                if let (Some((revision, _)), Some(old)) = (edit, was)
                    && revision > old.counted_at
                {
                    out.edits.push((id.clone(), m, revision));
                }
                out.states.push(state);
            }
        }
    }
    if e.drop {
        for s in prior {
            if s.measure != Measure::Complexity
                && s.outcome != Outcome::Unknown
                && !spared.contains(&(s.check.clone(), s.measure))
            {
                out.states.push(CodeState {
                    outcome: Outcome::Unknown,
                    value: None,
                    threshold: None,
                    blob: file.blob.clone(),
                    counted_at: rev,
                    changed_at: rev,
                    ..s
                });
            }
        }
        out.evidence = Some(String::new());
    }
    if !e.early() || !spared.is_empty() {
        out.evidence = Some(to_string(
            &object! {"blob"=>&file.blob,"functions"=>functions},
        ));
    }
    Ok(out)
}
