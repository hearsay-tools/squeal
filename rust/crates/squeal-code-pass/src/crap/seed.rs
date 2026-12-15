//! Seed existing functions quietly, and retire disabled measures and exclusions.
use super::step::{MEASURES, Step, meta};
use crate::store::{CodeCheck, CodeFile, CodeState, Measure, Outcome, Store};
use rusqlite::{Error, Result};
use squeal_json::{Object, Value, object, to_string};
use squeal_policy::InputMatcher;
use std::collections::HashSet;

// An older summary without `checks` judged both measures.
fn previously_enabled(summary: &Value, measure: Measure) -> bool {
    summary["checks"]
        .as_array()
        .is_none_or(|a| a.iter().any(|c| *c == measure.as_str()))
}

// checks.ts `without`: replace files in place, append checks after the retained
// fields. Only paths outside the previous file set can still be waiting.
fn emptied(summary: &Object, files: &Object) -> Value {
    let mut next = Object::new();
    for (key, value) in summary.iter() {
        match key.as_str() {
            Some("files") => next.insert(key, Object::new()),
            Some("checks" | "quiet" | "brought") => (),
            _ => next.insert(key, value.clone()),
        }
    }
    next.insert("checks", Value::Array(Vec::new()));
    let gone: HashSet<_> = files.iter().map(|(path, _)| path).collect();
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
        let kept: Object = paths
            .iter()
            .filter(|(p, _)| !gone.contains(p))
            .map(|(p, v)| (p, v.clone()))
            .collect();
        if !kept.is_empty() {
            next.insert("brought", kept);
        }
    }
    next.into()
}

impl Step<'_> {
    pub(super) fn disable_all(&self, db: &Store, summary: &Value) -> Result<()> {
        let (Some(prior), Some(files)) = (summary.as_object(), summary["files"].as_object()) else {
            return Ok(());
        };
        let off: Vec<_> = MEASURES
            .into_iter()
            .filter(|&m| previously_enabled(summary, m))
            .collect();
        if off.is_empty() || summary["v"] != 1 || summary["since"].as_i64().is_none() {
            return Ok(());
        }
        let key = format!("coverage:{}", self.worktree);
        let next = to_string(&emptied(prior, files));
        db.write(|| {
            self.remove_checks(db, &off, &[], true)?;
            for (p, _) in files.iter() {
                db.set_meta(&format!("{key}:{}", p.to_string_lossy()), None)?;
            }
            db.set_meta(&key, Some(&next))
        })
    }

    fn remove_checks(
        &self,
        db: &Store,
        off: &[Measure],
        left: &[String],
        notify: bool,
    ) -> Result<()> {
        let w = self.worktree;
        for &m in off {
            db.remove_measure(w, m, None)?;
        }
        for path in left {
            for m in MEASURES {
                db.remove_measure(w, m, Some(path))?;
            }
        }
        if notify {
            let change = object! {
                "revision" => self.revision, "at" => self.at,
                "off" => off.iter().copied().map(Measure::as_str).collect::<Vec<_>>(),
                "excluded" => left.len() as i64
            };
            db.set_meta(&format!("coverageChange:{w}"), Some(&to_string(&change)))?;
        }
        Ok(())
    }

    pub(super) fn included(
        &self,
        db: &Store,
        summary: &Value,
        reseed: &mut bool,
    ) -> Result<Vec<CodeFile>> {
        let w = self.worktree;
        let exclude = InputMatcher::new(&self.exclude)
            .map_err(|s| Error::InvalidParameterName(s.to_string_lossy().into_owned()))?;
        let mut off = Vec::new();
        for m in MEASURES {
            let had = previously_enabled(summary, m);
            if !self.enabled(m) && had {
                off.push(m);
            }
            *reseed |= self.enabled(m) && !had;
        }
        let mut files = Vec::new();
        let mut left = Vec::new();
        let was = InputMatcher::new(
            summary["exclude"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_js_str),
        )
        .map_err(|s| Error::InvalidParameterName(s.to_string_lossy().into_owned()))?;
        for f in db.files(w)? {
            if exclude.matches(&f.path) {
                if db
                    .states(w, &f.path)?
                    .iter()
                    .any(|s| self.enabled(s.measure))
                {
                    left.push(f.path);
                }
            } else if !f.too_big {
                *reseed |= was.matches(&f.path);
                files.push(f);
            }
        }
        if !off.is_empty() || !left.is_empty() {
            db.write(|| self.remove_checks(db, &off, &left, !summary.is_null()))?;
        }
        Ok(files)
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
            db.write(|| {
                for state in states {
                    db.put_state(w, &state)?;
                }
                Ok(())
            })?;
        }
        Ok(true)
    }
}
