//! D7 steps 1-3. Finish every external input call before starting the write.
use super::*;
use squeal_json::JsString;
use squeal_policy::InputMatcher;
pub(super) fn matcher(patterns: &[String]) -> Result<InputMatcher> {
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
        if !same || self.records.refused || *rev != self.source.revision {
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
    /// On an edit, skip settled checks outside the changed, quiet and program sets.
    /// A hold can also need a settled check's commit provenance.
    pub fn read_states(&mut self, all: bool) -> Result<()> {
        let paths: Vec<_> = if all {
            Vec::new()
        } else {
            self.changed
                .iter()
                .chain(&self.records.quiet)
                .chain(&self.records.whole)
                .map(|&id| self.paths.name(id).to_owned())
                .collect()
        };
        let states = self.store.read(|db| {
            let list = |paths, outcome| {
                db.states(
                    &self.o.worktree_id,
                    LintStateFilter {
                        tool: Some(self.o.tool),
                        paths,
                        outcome,
                    },
                )
            };
            if all {
                return list(None, None);
            }
            let mut rows = list(None, Some(LintOutcome::Pending))?;
            if !paths.is_empty() {
                rows.extend(list(Some(&paths), None)?);
            }
            Ok(rows)
        })?;
        self.states = states
            .into_iter()
            .map(|s| (self.paths.intern(&s.check.path), s))
            .collect();
        // One that got its answer since is loud again, also if it waits anew.
        self.records.quiet.retain(|id| {
            self.states
                .get(id)
                .is_some_and(|s| matches!(s.outcome, LintOutcome::Pending | LintOutcome::Unknown))
        });
        Ok(())
    }
    pub fn rekey(&mut self, p: &mut dyn LintProvider, keys: &mut Keys) -> Result<()> {
        let mode = self.mode(keys);
        self.read_states(
            matches!(mode, Some(PassMode::Config | PassMode::First))
                || self.records.refused
                || self.holds().is_some(),
        )?;
        let Some(mode) = mode else {
            return Ok(());
        };
        let edit = mode == PassMode::Edit;
        let mut all: Set = if edit {
            self.changed.clone()
        } else {
            self.listed.keys().copied().collect()
        };
        // Those that a refused call left waiting did not change, but no key
        // says so: a hold would keep the ones whose answer is known.
        if !edit || self.records.refused {
            all.extend(self.states.keys());
        }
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
            if why.starts_with(source::INPUT_ERROR) {
                return self.unavailable(p, why);
            }
            self.report.failed = Some(why.clone());
            let mut batch = LintBatch::default();
            let mut writes = vec![];
            for id in candidates {
                if self.states.contains_key(&id) {
                    let state = self.moved(id, Some(why.clone()));
                    self.states.insert(id, state.clone());
                    writes.push(state);
                }
            }
            batch.states(writes);
            self.records.failed(&mut batch, &why);
            return self.store.commit(batch);
        }
        for &id in &asked {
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
        let hits = self.hits(&candidates, keys)?;
        if let Err(e) = self
            .prove()
            .and_then(|_| self.prove_configs(p, keys, &asked))
        {
            return self.unavailable(p, e.off);
        }
        // Extension probes outside the policy do not own checks.
        for id in extra {
            keys.unavailable.remove(&id);
        }
        self.commit_keys(keys, mode, candidates, others, hits)
    }
    fn commit_keys(
        &mut self,
        keys: &Keys,
        mode: PassMode,
        candidates: Vec<Id>,
        others: Vec<Id>,
        hits: HashMap<Id, LintResult>,
    ) -> Result<()> {
        let mut changes = self.judgments(candidates.iter().copied().filter(|id| {
            mode == PassMode::Edit && (hits.contains_key(id) || !keys.keys.contains_key(id))
        }))?;
        let mut writes = vec![];
        for id in candidates {
            if keys.unavailable.contains(&id) {
                let state = self.moved(id, Some(source::UNAVAILABLE.into()));
                self.states.insert(id, state.clone());
                writes.push(state);
                continue;
            }
            let Some(key) = keys.keys.get(&id) else {
                if self.states.contains_key(&id) {
                    self.judge(&mut changes, id, None, mode);
                }
                continue;
            };
            if let Some(result) = hits.get(&id) {
                self.hit(&mut changes, id, result, mode);
            } else {
                self.states.insert(id, self.moved(id, None));
                if mode != PassMode::Edit {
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
        changes.batch.states(writes);
        self.write_keying(&mut changes.batch, keys, mode)?;
        self.commit(changes.batch, &[])
    }
}
