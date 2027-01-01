//! Seed existing functions quietly, and retire disabled measures and exclusions.
use super::{
    Step,
    batch::Switch,
    snapshot::{Input, Prior},
    step::MEASURES,
};
use crate::count::FileCount;
use crate::store::{CodeCheck, CodeFile, CodeState, Measure, Outcome, StoreTx};
use rusqlite::{Error, Result};
use squeal_json::{JsString, Object, Value, object, to_string};
use squeal_policy::InputMatcher;
use std::collections::HashSet;

// An older summary without `checks` judged both measures.
fn previously_enabled(summary: &Value, measure: Measure) -> bool {
    summary["checks"]
        .as_array()
        .is_none_or(|a| a.iter().any(|c| *c == measure.as_str()))
}

// checks.ts `without`: replace files in place, append checks after the retained
// fields. A newly enabled measure is not judged until after the seed.
fn without(summary: &Object, gone: &HashSet<JsString>, retained: &[Measure]) -> Value {
    let keep = |paths: &Object| -> Object {
        if gone.is_empty() {
            return paths.clone();
        }
        paths
            .iter()
            .filter(|(p, _)| !gone.contains(*p))
            .map(|(p, v)| (p, v.clone()))
            .collect()
    };
    let mut next = Object::new();
    for (key, value) in summary.iter() {
        match (key.as_str(), value) {
            (Some("files"), Value::Object(files)) => next.insert(key, keep(files)),
            (Some("checks" | "quiet" | "brought"), _) => (),
            _ => next.insert(key, value.clone()),
        }
    }
    if retained.len() != MEASURES.len() {
        next.insert(
            "checks",
            retained
                .iter()
                .copied()
                .map(Measure::as_str)
                .collect::<Vec<_>>(),
        );
    }
    if let Some(paths) = summary.get("quiet").and_then(Value::as_array) {
        let kept: Vec<_> = paths
            .iter()
            .filter(|p| p.as_js_str().is_some_and(|p| !gone.contains(p)))
            .cloned()
            .collect();
        if !kept.is_empty() {
            next.insert("quiet", kept);
        }
    }
    if let Some(paths) = summary.get("brought").and_then(Value::as_object) {
        let kept = keep(paths);
        if !kept.is_empty() {
            next.insert("brought", kept);
        }
    }
    next.into()
}

/// Retain the intermediate summary: a policy switch must survive a later
/// rejected judgment, and the final write compares against this summary.
#[derive(Default)]
pub(super) struct Checks {
    pub reseed: bool,
    off: Vec<Measure>,
    retained: Vec<Measure>,
    left: Vec<String>,
    switch: Option<Switch>,
    had_summary: bool,
}
impl Step<'_> {
    pub(super) fn checks(
        &self,
        inventory: Vec<CodeFile>,
        summary: &mut Value,
    ) -> Result<(Checks, Vec<CodeFile>)> {
        let idle = !self.crap && !self.uncovered;
        let (retained, off): (Vec<_>, Vec<_>) = MEASURES
            .into_iter()
            .filter(|&m| previously_enabled(summary, m))
            .partition(|&m| self.enabled(m));
        if idle && (summary.is_null() || off.is_empty()) {
            return Ok((Checks::default(), Vec::new()));
        }
        let mut reseed = self.reseed
            || MEASURES
                .into_iter()
                .any(|m| self.enabled(m) && !retained.contains(&m));
        let mut files = Vec::new();
        let mut left = Vec::new();
        let was = summary["exclude"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_js_str);
        let changed = !was.clone().eq(&self.exclude);
        if !idle {
            let exclude = InputMatcher::new(&self.exclude)
                .map_err(|s| Error::InvalidParameterName(s.to_string_lossy().into_owned()))?;
            let previous = InputMatcher::new(was)
                .map_err(|s| Error::InvalidParameterName(s.to_string_lossy().into_owned()))?;
            for f in inventory {
                if exclude.matches(&f.path) {
                    if changed {
                        left.push(f.path);
                    }
                } else if !f.too_big {
                    reseed |= previous.matches(&f.path);
                    files.push(f);
                }
            }
        }
        let mut checks = Checks {
            reseed,
            off,
            retained,
            left,
            switch: None,
            had_summary: !summary.is_null(),
        };
        if !checks.off.is_empty() || changed {
            checks.switch = Some(checks.remove(self.worktree, summary));
        }
        Ok((checks, files))
    }
}
impl Checks {
    fn remove(&self, w: &str, summary: &mut Value) -> Switch {
        let mut switch = Switch::default();
        switch.removals.extend(self.off.iter().map(|&m| (m, None)));
        let Some(prior) = summary.as_object() else {
            return switch;
        };
        let key = format!("coverage:{w}");
        let gone: HashSet<JsString> = if self.retained.is_empty() {
            summary["files"]
                .as_object()
                .into_iter()
                .flat_map(Object::iter)
                .map(|(path, _)| path.clone())
                .collect()
        } else {
            self.left.iter().map(JsString::from).collect()
        };
        let next = without(prior, &gone, &self.retained);
        for path in gone {
            switch
                .updates
                .set(format!("{key}:{}", path.to_string_lossy()), None);
        }
        if &next != summary {
            switch.updates.set(key, Some(to_string(&next)));
            *summary = next;
        }
        switch
    }
    pub fn read_exclusions(&mut self, db: &StoreTx, w: &str) -> Result<()> {
        let mut had = Vec::new();
        for path in self.left.drain(..) {
            if db
                .states(w, &path)?
                .iter()
                .any(|s| self.retained.contains(&s.measure))
            {
                had.push(path);
            }
        }
        self.left = had;
        Ok(())
    }
    pub fn finish(mut self, step: &Step, files: &mut [Input]) -> Option<Switch> {
        let mut switch = self.switch.take()?;
        for path in &self.left {
            for &m in &self.retained {
                switch.removals.push((m, Some(path.clone())));
            }
        }
        if self.had_summary && (!self.off.is_empty() || !self.left.is_empty()) {
            let change = object! {
                "revision" => step.revision, "at" => step.at,
                "off" => self.off.iter().copied().map(Measure::as_str).collect::<Vec<_>>(),
                "excluded" => self.left.len() as i64
            };
            switch.updates.set(
                format!("coverageChange:{}", step.worktree),
                Some(to_string(&change)),
            );
        }
        // Judge against the post-switch state, not the original snapshot.
        for input in files {
            input
                .prior
                .states
                .retain(|s| !self.off.contains(&s.measure));
        }
        Some(switch)
    }
}

/// The new seed rows of one file.
#[derive(Default)]
pub(super) struct Seeds {
    /// In the place of a stored state.
    pub over: Vec<CodeState>,
    /// The store has no state yet, or an "unknown" of a first judgement that was
    /// cut. The judgement of the same step takes its place there, and a step
    /// that is cut before leaves the store as it is: the next one seeds again.
    pub new: Vec<CodeState>,
}
impl Seeds {
    /// Without those that the same step judged.
    pub fn left(mut self, judged: &[CodeState]) -> Vec<CodeState> {
        let judged: HashSet<_> = judged.iter().map(|s| (&s.check, s.measure)).collect();
        self.new
            .retain(|s| !judged.contains(&(&s.check, s.measure)));
        self.over.append(&mut self.new);
        self.over
    }
}

/// Overlay new seed rows on the prior states so a first failure stays quiet
/// without writing and re-reading anything during computation.
pub(super) fn seed(
    step: &Step,
    file: &CodeFile,
    count: &FileCount,
    prior: &mut Prior,
    reset: bool,
    first: bool,
) -> Seeds {
    let mut seeds = Seeds::default();
    let mut existing = std::collections::HashMap::new();
    for (i, s) in prior.states.iter().enumerate() {
        existing.insert((s.check.clone(), s.measure), i);
    }
    for f in &count.functions {
        let check = CodeCheck {
            path: file.path.clone(),
            qualified_name: f.qualified_name.clone(),
            occurrence: f.occurrence,
        };
        for m in MEASURES {
            let old = existing.get(&(check.clone(), m));
            let stays = |&i: &usize| !(first && prior.states[i].outcome == Outcome::Unknown);
            if !step.enabled(m) || (!reset && old.is_some_and(stays)) {
                continue;
            }
            // An edit since the cut still counts as one.
            let left = old.filter(|_| first).map(|&i| &prior.states[i]);
            let at = left.map_or(step.revision, |s| s.counted_at);
            let state = CodeState {
                check: check.clone(),
                measure: m,
                outcome: Outcome::Pending,
                value: None,
                threshold: None,
                blob: file.blob.clone(),
                counted_at: at,
                changed_at: at,
            };
            let seeds = match reset && old.is_some() {
                true => &mut seeds.over,
                false => &mut seeds.new,
            };
            seeds.push(state.clone());
            match old {
                Some(&i) => prior.states[i] = state,
                None => prior.states.push(state),
            }
        }
    }
    seeds
}
