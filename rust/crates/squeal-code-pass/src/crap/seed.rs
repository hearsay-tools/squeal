//! Seed existing functions quietly, and retire disabled measures and exclusions.
use super::step::{MEASURES, Step, meta};
use crate::store::{CodeCheck, CodeFile, CodeState, Measure, Outcome, Store};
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

impl Step<'_> {
    pub(super) fn apply_checks(
        &self,
        db: &Store,
        summary: &mut Value,
        reseed: &mut bool,
    ) -> Result<Vec<CodeFile>> {
        let idle = !self.crap && !self.uncovered;
        let (retained, off): (Vec<_>, Vec<_>) = MEASURES
            .into_iter()
            .filter(|&m| previously_enabled(summary, m))
            .partition(|&m| self.enabled(m));
        if idle && (summary.is_null() || off.is_empty()) {
            return Ok(Vec::new());
        }
        *reseed |= MEASURES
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
            for f in db.files(self.worktree)? {
                if exclude.matches(&f.path) {
                    if changed {
                        left.push(f.path);
                    }
                } else if !f.too_big {
                    *reseed |= previous.matches(&f.path);
                    files.push(f);
                }
            }
        }
        if !off.is_empty() || changed {
            *summary = self.remove_checks(db, summary, &retained, &off, &left)?;
        }
        Ok(files)
    }

    fn remove_checks(
        &self,
        db: &Store,
        summary: &Value,
        retained: &[Measure],
        off: &[Measure],
        left: &[String],
    ) -> Result<Value> {
        let w = self.worktree;
        let key = format!("coverage:{w}");
        let gone: HashSet<JsString> = if retained.is_empty() {
            summary["files"]
                .as_object()
                .into_iter()
                .flat_map(Object::iter)
                .map(|(path, _)| path.clone())
                .collect()
        } else {
            left.iter().map(JsString::from).collect()
        };
        let next = summary
            .as_object()
            .map_or(Value::Null, |prior| without(prior, &gone, retained));
        db.write(|_| {
            let mut had = Vec::new();
            for path in left {
                if db
                    .states(w, path)?
                    .iter()
                    .any(|s| retained.contains(&s.measure))
                {
                    had.push(path);
                }
            }
            for &m in off {
                db.remove_measure(w, m, None)?;
            }
            for path in &had {
                for &m in retained {
                    db.remove_measure(w, m, Some(path))?;
                }
            }
            // Before the first judgment, only discarded seed states can exist.
            if summary.is_null() {
                return Ok(Value::Null);
            }
            for path in &gone {
                db.set_meta(&format!("{key}:{}", path.to_string_lossy()), None)?;
            }
            if !off.is_empty() || !had.is_empty() {
                let change = object! {
                    "revision" => self.revision, "at" => self.at,
                    "off" => off.iter().copied().map(Measure::as_str).collect::<Vec<_>>(),
                    "excluded" => had.len() as i64
                };
                db.set_meta(&format!("coverageChange:{w}"), Some(&to_string(&change)))?;
            }
            if &next != summary {
                db.set_meta(&key, Some(&to_string(&next)))?;
            }
            Ok(next)
        })
    }

    pub(super) fn seed(
        &self,
        db: &Store,
        files: &[CodeFile],
        start: bool,
        reset: bool,
    ) -> Result<bool> {
        let w = self.worktree;
        let failed = meta(db, &format!("uncountable:{w}"))?;
        for batch in files.chunks(32) {
            let mut states = Vec::new();
            for file in batch {
                let Some(count) = db.count(file)? else {
                    let f = &failed[file.path.as_str()];
                    if start && (f["blob"] != file.blob.as_str() || !f["retryAt"].is_null()) {
                        return Ok(false);
                    }
                    continue;
                };
                let old: HashSet<_> = db
                    .states(w, &file.path)?
                    .into_iter()
                    .map(|s| (s.check, s.measure))
                    .collect();
                for f in count.functions {
                    let check = CodeCheck {
                        path: file.path.clone(),
                        qualified_name: f.qualified_name,
                        occurrence: f.occurrence,
                    };
                    for m in MEASURES {
                        if self.enabled(m) && (reset || !old.contains(&(check.clone(), m))) {
                            states.push(CodeState {
                                check: check.clone(),
                                measure: m,
                                outcome: Outcome::Pending,
                                value: None,
                                threshold: None,
                                blob: file.blob.clone(),
                                counted_at: self.revision,
                                changed_at: self.revision,
                            });
                        }
                    }
                }
            }
            db.write(|_| {
                for state in states {
                    db.put_state(w, &state)?;
                }
                Ok(())
            })?;
        }
        Ok(true)
    }
}
