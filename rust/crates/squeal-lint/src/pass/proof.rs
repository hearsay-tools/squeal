//! A listed blob may be a symlink spelling. An outside blob can disappear
//! while a part waits for capacity. Neither proves what a provider will read.
use super::*;

impl Round<'_> {
    pub fn prove(&self) -> std::result::Result<(), LintOff> {
        let snapshot = self.session.snapshot.as_ref().unwrap();
        let env = &snapshot.environment;
        for path in snapshot.declaration.config_files.iter().chain(&env.closure) {
            let bytes = source::read(&self.o.root, path).map_err(|_| source::unavailable(path))?;
            if self.blob(path) != Some(&blob_hash(&bytes, self.o.format)) {
                return Err(source::unavailable(path));
            }
        }
        for (&id, blob) in &self.outside {
            let path = self.paths.name(id);
            let now = source::optional(&self.o.root, path)?.map(|b| blob_hash(&b, self.o.format));
            if now != *blob || now.is_none() && env.held.contains_key(path) {
                return Err(source::unavailable(path));
            }
        }
        Ok(())
    }

    /// No key can stand for this environment. Keep the last judgment only
    /// for comparison, and require a fresh keying even at the same revision.
    pub fn unavailable(&mut self, provider: &mut dyn LintProvider, why: String) -> Result<()> {
        if self.session.open {
            provider.close();
        }
        *self.session = Session::default();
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
}
