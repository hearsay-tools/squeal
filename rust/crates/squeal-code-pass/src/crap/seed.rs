//! Seed existing functions quietly, and retire disabled measures and exclusions.
use super::step::{MEASURES, Step, meta};
use crate::store::{CodeCheck, CodeFile, CodeState, Measure, Outcome, Store};
use rusqlite::{Error, Result};
use squeal_json::{Value, object, to_string};
use squeal_policy::InputMatcher;
use std::collections::HashSet;
impl Step<'_> {
    pub(super) fn clear(&self, db: &Store, summary: &Value) -> Result<()> {
        let w = self.worktree;
        db.write(|| {
            for m in MEASURES {
                db.remove_measure(w, m, None)?;
            }
            if let Some(files) = summary["files"].as_object() {
                for (p, _) in files.iter() {
                    db.set_meta(&format!("coverage:{w}:{}", p.to_string_lossy()), None)?;
                }
            }
            db.set_meta(&format!("coverage:{w}"), None)
        })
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
        let checks = summary["checks"].as_array();
        let mut off = Vec::new();
        for m in MEASURES {
            let had = checks.is_none_or(|a| a.iter().any(|c| *c == m.as_str()));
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
            db.write(|| {
                for &m in &off {
                    db.remove_measure(w, m, None)?;
                }
                for path in &left {
                    for m in MEASURES {
                        db.remove_measure(w, m, Some(path))?;
                    }
                }
                if !summary.is_null() {
                    let change = object! {
                        "revision" => self.revision, "at" => self.at,
                        "off" => off.into_iter().map(Measure::as_str).collect::<Vec<_>>(),
                        "excluded" => left.len() as i64
                    };
                    db.set_meta(&format!("coverageChange:{w}"), Some(&to_string(&change)))?;
                }
                Ok(())
            })?;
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
