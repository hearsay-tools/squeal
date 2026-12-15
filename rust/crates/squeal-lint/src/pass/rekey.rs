//! D7 steps 1-3. Finish every external input call before starting the write.
use super::*;
use squeal_json::JsString;
use squeal_policy::InputMatcher;
fn matcher(patterns: &[String]) -> Result<InputMatcher> {
    let patterns: Vec<_> = patterns.iter().map(JsString::from).collect();
    InputMatcher::new(&patterns)
        .map_err(|p| rusqlite::Error::InvalidParameterName(format!("lint glob: {p:?}")))
}
impl Round<'_> {
    fn mode(&self, keys: &mut Keys) -> Option<PassMode> {
        let Some((rev, prior)) = &self.records.cursor else {
            return Some(PassMode::First);
        };
        let same = prior == &keys.environment;
        if (!same && !keys.grown_by_lint(self, prior))
            || self
                .changed
                .iter()
                .any(|&id| state::config(self.o.tool, self.paths.name(id)))
        {
            return Some(PassMode::Config);
        }
        if !same || *rev != self.source.revision {
            return Some(PassMode::Edit);
        }
        if !self.records.whole.is_empty() {
            keys.ensure_segment(self);
            if keys.segment != self.records.segment {
                return Some(PassMode::Edit);
            }
        }
        None
    }
    pub fn rekey(&mut self, p: &mut dyn LintProvider, keys: &mut Keys) -> Result<()> {
        let Some(mode) = self.mode(keys) else {
            return Ok(());
        };
        let edit = mode == PassMode::Edit;
        let all = if edit {
            self.changed.clone()
        } else {
            self.listed
                .keys()
                .chain(self.states.keys())
                .copied()
                .collect()
        };
        let candidates = self.paths.sorted(&all);
        let include = matcher(&self.policy.include)?;
        let exclude = matcher(&self.policy.exclude)?;
        let ignored: HashSet<_> = self.source.ignored.iter().map(String::as_str).collect();
        let mut extensions = if edit {
            self.records.extensions.clone()
        } else {
            vec![]
        };
        let mut picked = vec![];
        let mut extra = vec![];
        for &id in &candidates {
            let path = self.paths.name(id);
            if ignored.contains(path) || under_modules(path) {
                continue;
            }
            if include.matches(path) && !exclude.matches(path) {
                picked.push(id);
            } else if !holds_blob(path, &extensions) {
                extra.push(id);
            }
        }
        let asked = [picked.as_slice(), extra.as_slice()].concat();
        if let Err(why) = keys.inputs(self, p, &asked) {
            self.report.failed = Some(why.clone());
            let db = lock(self.store)?;
            return db.transaction(|| {
                let mut writes = vec![];
                for id in candidates {
                    if self.states.contains_key(&id) {
                        let state = self.moved(id, Some(why.clone()));
                        self.states.insert(id, state.clone());
                        writes.push(state);
                    }
                }
                db.upsert_states(&writes)?;
                self.records.failed(&db, &why)
            });
        }
        for id in asked {
            let path = self.paths.name(id);
            if keys.inputs.get(&id).is_some_and(Option::is_some) && !holds_blob(path, &extensions) {
                extensions.push(lint::extname(path).to_owned());
            }
        }
        self.records.extensions = sorted_unique(extensions);
        keys.key(self, &picked);
        if !edit {
            self.records.whole.clear();
            self.records.quiet.clear();
            self.records.edited.clear();
        }
        for &id in &candidates {
            if keys.keys.contains_key(&id) && keys.whole(id) {
                self.records.whole.insert(id);
            } else {
                self.records.whole.remove(&id);
            }
        }
        if !self.records.whole.is_empty() {
            keys.ensure_segment(self);
        }
        let others = if edit && self.records.segment != keys.segment {
            self.records
                .whole
                .difference(&all)
                .copied()
                .collect::<Vec<_>>()
        } else {
            vec![]
        };
        self.records.segment = keys.segment.clone();
        self.first = if edit {
            self.changed.clone()
        } else {
            self.source
                .after(self.source.revision - 1)
                .map(|p| self.paths.intern(p))
                .collect()
        };
        self.session.feed.extend(
            self.changed
                .intersection(&keys.program)
                .filter(|p| self.listed.contains_key(p)),
        );
        self.report.keyed += keys.keys.len();
        if !self.report.grew {
            self.report.mode = mode;
        }
        let db = lock(self.store)?;
        db.transaction(|| {
            let mut writes = vec![];
            for id in candidates {
                let Some(key) = keys.keys.get(&id) else {
                    if self.states.contains_key(&id) {
                        self.judge(&db, id, None, mode)?;
                    }
                    continue;
                };
                if let Some(result) = db.result(&self.check(id), key)? {
                    self.hit(&db, id, &result, mode)?;
                } else {
                    self.states.insert(id, self.moved(id, None));
                    if !edit {
                        self.records.quiet.insert(id);
                    }
                    if self.records.timeouts.get(&id) != Some(key) {
                        self.records.timeouts.remove(&id);
                    }
                }
                writes.push(self.states[&id].clone());
            }
            for id in others {
                if let Some(s) = self.states.get_mut(&id)
                    && !s.stale
                    && s.outcome != LintOutcome::Pending
                {
                    s.stale = true;
                    writes.push(s.clone());
                    self.report.stale += 1;
                }
            }
            self.records
                .edited
                .extend(self.changed.intersection(&self.records.quiet));
            self.records
                .edited
                .retain(|id| self.records.quiet.contains(id));
            db.upsert_states(&writes)?;
            self.write_keying(&db, keys, mode)
        })
    }
}
