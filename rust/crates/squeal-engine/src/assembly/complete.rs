use super::*;
impl WorktreeEngine {
    pub(super) fn refresh(&mut self) -> io::Result<Option<Index>> {
        if self.hosts.is_empty() && !self.tentative_inventory() {
            return Err(io::Error::other("no runner host"));
        }
        if self.hosts.iter().any(|h| h.omitted() != 0) {
            return Err(io::Error::other("host omitted test files"));
        }
        let observation = Observation {
            policy: &self.config.loaded.policy,
            producers: &self.scan.producers,
            environments: &self.scan.environments,
            closures: &self.scan.closures,
        };
        self.keying.refresh_for(
            &mut self.ledger,
            &mut self.listing,
            &observation,
            self.flight.as_mut().map(|f| &mut f.others),
        )
    }
    pub(super) fn key(&mut self) -> io::Result<()> {
        if let Some(index) = self.refresh()? {
            if !self.check_project_nodes() {
                return Ok(());
            }
            if let Some(kit) = &mut self.kit {
                kit.capture(&self.ledger, &self.scan, &index, &self.inventory)?;
            }
            self.publishing =
                Some(
                    self.inventory
                        .replace(&self.scan, index, &mut self.ledger, &self.config)?,
                );
            if self.flight.is_none() {
                self.scan = Scan::default();
            }
            self.state = State::Publish;
            self.submit()?;
        } else {
            self.watch.request_reconcile();
        }
        Ok(())
    }
    /// A writer ack may have taken arbitrarily long. Do not spend the discovery
    /// fence twice. Recheck even directory-only and non-git install inputs here.
    pub(super) fn complete(&mut self, at: i64) -> io::Result<()> {
        if self.completion_moved(at)? {
            return Ok(());
        }
        let config = Config::read(&self.reg)?;
        if !self.config.same_settings(&config) {
            self.invalidate_hosts();
            return Ok(());
        }
        let Some(index) = self.refresh()? else {
            self.state = State::Dirty;
            self.watch.request_reconcile();
            return Ok(());
        };
        let old = self.inventory.index.as_ref().unwrap();
        if index.rows().len() != old.rows().len()
            || index.projects.iter().any(|(name, project)| {
                old.projects.get(name).is_none_or(|p| {
                    p.installed != project.installed || p.environment != project.environment
                })
            })
            || self.inventory.files(&self.ledger).any(|(id, f)| {
                self.scan.incomplete.get(&f).map(String::as_str) != self.inventory.incomplete(id)
                    || index
                        .get(&self.ledger, &f)
                        .is_none_or(|k| k.key != self.inventory.key(&self.ledger, &f))
            })
        {
            self.invalidate_hosts();
            return Ok(());
        }
        if !self.check_project_nodes() {
            return Ok(());
        }
        self.inventory.admissions = std::mem::take(&mut self.scan.admissions);
        self.inventory.index = Some(index);
        self.scan = Scan::default();
        self.finish(at)
    }
}
