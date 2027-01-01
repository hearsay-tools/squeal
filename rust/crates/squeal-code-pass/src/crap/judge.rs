//! First observation, changes under the old threshold too, and early recovery.
use super::{
    Joined, Step, Unknown,
    evidence::{Evidence, Sources},
    join_coverage, score,
    snapshot::Prior,
};
use crate::{
    count::FileCount,
    store::{CodeCheck, CodeFile, CodeState, Measure, Outcome, Transition},
};
use squeal_json::{Object, Value, object, parse, to_string};
use std::collections::{HashMap, HashSet};

fn evidence(j: &Joined, Sources { by, names, .. }: &Sources) -> Value {
    let mut tests = vec![0_u64; by.first().map_or(0, Vec::len)];
    for &i in &j.run_by {
        for (all, some) in tests.iter_mut().zip(&by[i]) {
            *all |= some;
        }
    }
    let count: u32 = tests.iter().map(|word| word.count_ones()).sum();
    let mut a = vec![j.lines.into(), j.covered.into(), i64::from(count).into()];
    let first = (0..names.len()).filter(|rank| {
        tests
            .get(rank / 64)
            .is_some_and(|w| w >> (rank % 64) & 1 == 1)
    });
    a.extend(first.take(3).map(|rank| names[rank].into()));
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
/// A result. Only these, as the earlier state, make a change that is told.
pub(super) fn known(state: &CodeState) -> bool {
    matches!(state.outcome, Outcome::Pass | Outcome::Fail)
}
impl Changes {
    /// Takes the states without a result (032-1319). One that gets the mark of
    /// an edit stays, since the mark is written with the results.
    pub fn gaps(&mut self) -> Vec<CodeState> {
        let marked: HashSet<_> = self.edits.iter().map(|(id, m, _)| (id, *m)).collect();
        let stays = |s: &CodeState| known(s) || marked.contains(&(&s.check, s.measure));
        let (stay, gaps) = std::mem::take(&mut self.states)
            .into_iter()
            .partition(stays);
        self.states = stay;
        gaps
    }
}
pub(super) fn judge(
    prior: Prior,
    step: &Step,
    file: &CodeFile,
    count: &FileCount,
    e: &Evidence,
    quiet: bool,
    brought: i64,
) -> Changes {
    let rev = step.revision;
    let mut out = Changes::default();
    let Prior {
        states: prior,
        edits,
        evidence: previous,
        stored,
    } = prior;
    let states: HashMap<_, _> = prior.iter().map(|s| ((&s.check, s.measure), s)).collect();
    let mut spared = HashSet::new();
    let mut functions = Object::new();
    let skipped = e.unknown == Some(Unknown::Skipped);
    if e.early()
        && !e.drop
        && let Some(s) = &previous
        && let Ok(v) = parse(s)
        && let Some(old) = v["functions"].as_object()
    {
        functions = old.clone();
    }
    let failing = prior
        .iter()
        .any(|s| s.measure != Measure::Complexity && s.outcome == Outcome::Fail);
    let eligible = e.eligible && (skipped || failing);
    out.reused = e.early() && eligible && e.reuse_early;
    if !e.early() || (eligible && !e.reuse_early) {
        out.judged = true;
        let sources: Vec<_> = e.sources.all.iter().map(AsRef::as_ref).collect();
        let joined = join_coverage(&count.functions, &sources, e.early());
        for (f, j) in count.functions.iter().zip(&joined) {
            let id = CodeCheck {
                path: file.path.clone(),
                qualified_name: f.qualified_name.clone(),
                occurrence: f.occurrence,
            };
            let key = format!("{}\0{}", id.qualified_name, id.occurrence);
            if !e.early() {
                functions.insert(&key, evidence(j, &e.sources));
            }
            if states
                .get(&(&id, Measure::Complexity))
                .is_some_and(|s| s.outcome == Outcome::Unknown)
            {
                continue;
            }
            let edit = edits
                .get(&id)
                .copied()
                .filter(|rev| !quiet && *rev > brought);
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
                    functions.insert(&key, evidence(j, &e.sources));
                    spared.insert((id.clone(), m));
                }
                if let Some(t) = crossing
                    && (!quiet || was.is_none())
                {
                    out.transitions.push(t);
                }
                if let (Some(revision), Some(old)) = (edit, was)
                    && revision > old.counted_at
                {
                    out.edits.push((id.clone(), m, revision));
                }
                out.states.push(state);
            }
        }
    }
    if e.drop {
        for s in &prior {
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
                    ..s.clone()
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
    if stored {
        out.states
            .retain(|s| states.get(&(&s.check, s.measure)) != Some(&s));
        out.evidence = out.evidence.filter(|text| previous.as_ref() != Some(text));
    }
    out
}
