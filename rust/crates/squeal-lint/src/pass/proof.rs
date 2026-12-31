//! A listed blob may be a symlink spelling. An outside blob can disappear
//! while a part waits for capacity. Neither proves what a provider will read.
use super::*;

fn check_held(
    env: &LintEnvironment,
    path: &str,
    blob: Option<&str>,
) -> std::result::Result<(), LintOff> {
    if let Some(h) = env.held.get(path) {
        if h.unobserved {
            return Err(LintOff {
                off: format!(
                    "{}the worker cannot hash its read of {path}",
                    source::INPUT_ERROR
                ),
            });
        }
        if blob.is_none() || !held::held_at(h, blob) {
            return Err(source::unavailable(path));
        }
    }
    Ok(())
}

impl Round<'_> {
    pub fn prove(&self) -> std::result::Result<(), LintOff> {
        let snapshot = self.session.snapshot.as_ref().unwrap();
        let env = &snapshot.environment;
        for path in snapshot.declaration.config_files.iter().chain(&env.closure) {
            let Some(blob) = self.blob(path) else {
                return Err(source::unavailable(path));
            };
            check_held(env, path, Some(blob))?;
            // Unlisted paths are checked below, including program inputs.
            if self.listed.contains_key(&self.paths.ids[path.as_str()])
                && !source::read(&self.o.root, path)
                    .is_ok_and(|bytes| blob_hash(&bytes, self.o.format) == blob)
            {
                return Err(source::unavailable(path));
            }
        }
        for (&id, blob) in &self.outside {
            let path = self.paths.name(id);
            let now = source::optional(&self.o.root, path)?.map(|b| blob_hash(&b, self.o.format));
            check_held(env, path, now.as_deref())?;
            if now != *blob {
                return Err(source::unavailable(path));
            }
        }
        Ok(())
    }

    /// Check just the folders supplied to inputs, including paths the tool
    /// excluded. A cached eligibility answer is still tied to those folders.
    pub fn prove_configs(
        &self,
        p: &dyn LintProvider,
        keys: &Keys,
        ids: &[Id],
    ) -> std::result::Result<(), LintOff> {
        let paths: Vec<_> = ids
            .iter()
            .filter(|id| keys.inputs.contains_key(id) && !keys.unavailable.contains(id))
            .map(|&id| self.paths.name(id))
            .collect();
        p.verify_configs(&paths)
    }

    /// Reads discovered during a part must be provable before deciding
    /// whether that part's results can be kept or need another keying.
    pub fn prove_after(&self, env: &LintEnvironment) -> std::result::Result<(), LintOff> {
        self.prove()?;
        for path in env.held.keys().chain(&env.closure) {
            if under_modules(path) || self.blob(path).is_some() {
                continue;
            }
            let bytes = source::read(&self.o.root, path).map_err(|_| source::unavailable(path))?;
            let hash = blob_hash(&bytes, self.o.format);
            check_held(env, path, Some(&hash))?;
        }
        Ok(())
    }

    /// No key can stand for this environment. Keep the last judgment only
    /// for comparison, and require a fresh keying even at the same revision.
    pub fn unavailable(&mut self, provider: &mut dyn LintProvider, why: String) -> Result<()> {
        if self.session.open {
            provider.close();
        }
        let written = self.session.written;
        *self.session = Session::default();
        self.session.written = written;
        if why.ends_with(source::WRITTEN) {
            return self.refused();
        }
        self.report.failed = Some(why.clone());
        self.read_states(true)?;
        let mut ids: Set = self.states.keys().copied().collect();
        let include = rekey::matcher(&self.policy.include)?;
        let exclude = rekey::matcher(&self.policy.exclude)?;
        let ignored: HashSet<_> = self.source.ignored.iter().map(String::as_str).collect();
        for &id in self.listed.keys() {
            let path = self.paths.name(id);
            if !under_modules(path)
                && !ignored.contains(path)
                && include.matches(path)
                && !exclude.matches(path)
            {
                ids.insert(id);
            }
        }
        let mut batch = LintBatch::default();
        batch.states(
            ids.into_iter()
                .map(|id| self.moved(id, Some(why.clone())))
                .collect(),
        );
        self.records.off(&mut batch, self.o.tool, None);
        self.records.failed(&mut batch, &why);
        batch.delete(&self.records.key("cursor"));
        self.store.commit(batch)
    }

    /// A config was written while the tool ran, and is as before again. Nobody
    /// knows which text the tool read, so the call is made again. The keys stay
    /// what they are, and with them what the agent was told and what not. After
    /// the keying only the files of the call wait. Before it no answer is known
    /// to be current: all wait, and the cursor says so to the next pass, which
    /// can be one of another process. For whoever reads the store meanwhile that
    /// is a full re-lint, as after another config: all are on the quiet list, no
    /// group holds them and the cursor has no environment, so an older version
    /// keys them anew. What is true stands in the mark.
    fn refused(&mut self) -> Result<()> {
        self.again();
        self.report.untaken = true;
        let mut batch = LintBatch::default();
        self.records.off(&mut batch, self.o.tool, None);
        if let Some((revision, environment)) = self.records.cursor.clone()
            && !self.keyed
        {
            self.read_states(true)?;
            let answered = |s: &LintKnownState| {
                !s.stale && matches!(s.outcome, LintOutcome::Pass | LintOutcome::Fail)
            };
            let answered = self.states.iter().filter(|(_, s)| answered(s));
            batch.states(answered.map(|(&id, _)| self.moved(id, None)).collect());
            let quiet = records::names(self.paths, &self.records.quiet);
            let refused = object! {"environment"=>&environment,"quiet"=>quiet};
            let cursor = object! {"revision"=>revision,"environment"=>"","refused"=>refused};
            batch.set(&self.records.key("cursor"), to_string(&cursor));
            let all = self.states.keys().copied().collect();
            let edited = &self.records.edited | &self.changed;
            for (name, set) in [("quiet", &all), ("edited", &edited)] {
                self.records.write_paths(&mut batch, self.paths, name, set);
            }
            batch.delete(&self.records.key("held"));
        }
        // It stays true when the revision moved meanwhile.
        batch.depends(Some(LintNeeds::default()));
        self.store.commit(batch)
    }
}
