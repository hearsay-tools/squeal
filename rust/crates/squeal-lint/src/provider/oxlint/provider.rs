use super::*;

impl LintProvider for OxlintProvider {
    fn use_lint_backend(&mut self, store: Arc<dyn LintBackend>) {
        self.cache.store = Some(store);
    }
    fn open(&mut self, format: ObjectFormat) -> Result<LintDeclaration, LintOff> {
        self.format = format;
        self.off = None;
        self.failures.clear();
        Ok(self.load()?.declaration.clone())
    }
    fn refresh(&mut self, level: LintRefresh) -> Result<LintSnapshot, LintOff> {
        if level != LintRefresh::None {
            self.off = None;
            self.failures.clear();
            self.ready = None;
        }
        if let Some(off) = &self.off {
            return Err(off.clone());
        }
        let ready = match &self.ready {
            Some(r) => r.clone(),
            None => self.load()?,
        };
        Ok(LintSnapshot {
            declaration: ready.declaration.clone(),
            environment: self.environment.clone(),
        })
    }
    fn inputs(&mut self, paths: &[String]) -> Result<BTreeMap<String, LintFileInputs>, String> {
        let names: Vec<_> = paths.iter().map(String::as_str).collect();
        let ready = self.prepare(&names).map_err(|e| e.off)?;
        if let Some(path) = &ready.configs.above {
            return Err(source::unavailable(path).off);
        }
        let mut inputs = BTreeMap::new();
        for p in paths {
            let config = ready.configs.inputs(p);
            inputs.insert(
                p.clone(),
                LintFileInputs {
                    config,
                    whole_program: ready.configs.import_plugin,
                },
            );
        }
        let mut linted = std::collections::BTreeSet::new();
        let mut ask = vec![];
        for p in paths {
            match self.cache.known(p) {
                Some(true) => {
                    linted.insert(p.clone());
                }
                Some(false) => {}
                None if self.cache.warm()
                    && likely(p)
                    && source::regular(&self.options.root, p).is_ok() =>
                {
                    linted.insert(p.clone());
                }
                None => ask.push(p.clone()),
            }
        }
        if !ask.is_empty() {
            let mut debug = self.debug_files(&ready, &ask).map_err(|e| e.off)?;
            if matches!(debug, Err((_, true))) {
                debug = self.debug_files(&ready, &ask).map_err(|e| e.off)?;
            }
            let listed = debug.map_err(|(reason, _)| reason)?;
            linted.extend(ask.into_iter().filter(|p| listed.contains(p)));
        }
        inputs.retain(|p, _| linted.contains(p));
        Ok(inputs)
    }
    fn verify_configs(&self, paths: &[&str]) -> Result<(), LintOff> {
        self.ready()?
            .configs
            .verify(&self.options.root, self.format, paths)
    }
    fn lint(&mut self, files: &[LintFile]) -> Result<LintRunReport, LintOff> {
        let names: Vec<_> = files.iter().map(|f| f.path.as_str()).collect();
        let ready = self.prepare(&names)?;
        if let Some(p) = &ready.configs.above {
            let results = run::unknowns(
                files,
                &format!("a config above the root applies: {p}"),
                false,
            );
            return Ok(self.report(&ready, results, BTreeMap::new()));
        }
        if files.is_empty() {
            return Ok(self.report(&ready, BTreeMap::new(), BTreeMap::new()));
        }
        let paths: Vec<_> = files.iter().map(|f| f.path.clone()).collect();
        // The bytes are compared below, after the call. A text that was there
        // only while the tool ran shows in the stamp alone (032-1225).
        let stamp = |p: &String| source::stamp(&self.options.root, p);
        let stamps: Vec<_> = paths.iter().map(stamp).collect();
        let run = self.run(
            &ready.install,
            &ready.configs,
            ready.configs.javascript,
            &["--format", "json", "--threads", "1", "--"],
            &paths,
        )?;
        let mut results = run.results(files);
        // Of this run alone: `debug_files` below runs no rule.
        self.asked = run.asked;
        if run.unknown.is_none()
            && let Some(count) = run
                .report
                .as_ref()
                .and_then(|v| v["number_of_files"].as_i64())
        {
            if count == results.len() as i64 {
                self.cache.remember(&paths, |_| true);
            } else {
                match self.debug_files(&ready, &paths)? {
                    Ok(linted) => {
                        for (p, result) in &mut results {
                            if !linted.contains(p) {
                                *result = LintFileResult::Unknown {
                                    unknown: "oxlint does not lint it now".into(),
                                    timed_out: false,
                                };
                            }
                        }
                    }
                    Err((reason, timeout)) => results = run::unknowns(files, &reason, timeout),
                }
            }
        }
        for (f, before) in files.iter().zip(stamps) {
            if source::stamp(&self.options.root, &f.path) != before {
                results.insert(f.path.clone(), LintFileResult::Moved);
            }
            let expected = f
                .blob
                .clone()
                .unwrap_or_else(|| blob_hash(f.text.as_bytes(), self.format));
            if disk(&self.options.root, &f.path, self.format).ok().as_ref() != Some(&expected) {
                results.insert(
                    f.path.clone(),
                    LintFileResult::Unknown {
                        unknown: "it changed while oxlint ran".into(),
                        timed_out: false,
                    },
                );
            }
        }
        Ok(self.report(&ready, results, run.held))
    }
    fn starts_anew(&self) -> Option<Duration> {
        // With code of the project the parts stay as they were (032-1209).
        let native = self.ready.as_ref().is_some_and(|r| r.configs.native);
        native.then_some(self.options.guard)
    }
    fn trial(&mut self, on: bool) {
        self.trial = on;
    }
    fn asked(&self) -> std::collections::HashSet<String> {
        self.asked.clone()
    }
    fn close(&mut self) {
        self.ready = None;
        self.cache.store = None;
        self.environment = Default::default();
    }
}
