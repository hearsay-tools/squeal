//! Freeze a basis for a whole pass. Provider reads during lint can move the *next*
//! basis but cannot silently change a key after its lookup.
use super::*;
use lint::{FileInputs, KeyBasis, LintKeyer};

pub fn key_basis(s: &LintSnapshot, installed: &str, node_major: i64) -> KeyBasis {
    let d = &s.declaration;
    KeyBasis {
        tool: d.tool.to_string(),
        tool_version: d.tool_version.clone(),
        provider_version: d.provider_version,
        config_files: d.config_files.clone(),
        closure: s.environment.closure.clone(),
        packages: s.environment.packages.clone(),
        env: s.environment.env.clone().into_iter().collect(),
        installed: installed.into(),
        node_major,
    }
}
pub fn environment_of(
    basis: &KeyBasis,
    policy: &LintPolicy,
    blob: impl FnMut(&str) -> Option<String>,
) -> String {
    lint::lint_environment(basis, &policy.include, &policy.exclude, blob)
}
pub(super) struct Keys {
    pub basis: KeyBasis,
    pub environment: String,
    pub segment: String,
    pub program: Set,
    pub inputs: HashMap<Id, Option<LintFileInputs>>,
    pub keys: HashMap<Id, String>,
    pub unavailable: Set,
}
impl Keys {
    pub fn new(r: &Round) -> Self {
        let s = r.session.snapshot.as_ref().unwrap();
        let basis = key_basis(s, &r.session.installed, r.o.node_major);
        let environment = environment_of(&basis, r.policy, |p| r.blob(p).map(str::to_owned));
        Self {
            basis,
            environment,
            segment: String::new(),
            program: s
                .environment
                .program
                .iter()
                .map(|p| r.paths.ids[p.as_str()])
                .collect(),
            inputs: HashMap::new(),
            keys: HashMap::new(),
            unavailable: Set::new(),
        }
    }
    pub fn whole(&self, id: Id) -> bool {
        self.inputs
            .get(&id)
            .is_some_and(|v| v.as_ref().is_some_and(|i| i.whole_program))
    }
    pub fn holds(&self, r: &Round, path: &str) -> bool {
        r.paths.ids.get(path).is_some_and(|id| {
            self.program.contains(id)
                || r.listed.contains_key(id) && holds_blob(path, &r.records.extensions)
        })
    }
    pub fn segment_moved(&self, r: &Round) -> bool {
        r.source.files.iter().any(|(p, hash)| {
            if !holds_blob(p, &r.records.extensions) {
                return false;
            }
            let bytes = source::segment(&r.o.root, p);
            !bytes.is_ok_and(|b| blob_hash(&b, r.o.format) == *hash)
        })
    }
    pub fn ensure_segment(&mut self, r: &Round) {
        if self.segment.is_empty() {
            let program: Vec<_> = self.program.iter().map(|&id| r.paths.name(id)).collect();
            self.segment = lint::program_segment(
                &r.source.files,
                &program,
                &r.records.extensions,
                &self.basis.installed,
                |p| r.blob(p).map(str::to_owned),
            );
        }
    }
    pub fn inputs(
        &mut self,
        r: &Round,
        p: &mut dyn LintProvider,
        ids: &[Id],
    ) -> std::result::Result<(), String> {
        r.prove().map_err(|e| e.off)?;
        let (missing, unavailable): (Vec<_>, Vec<_>) = ids
            .iter()
            .copied()
            .filter(|id| !self.inputs.contains_key(id) && r.listed.contains_key(id))
            .partition(|&id| source::regular(&r.o.root, r.paths.name(id)).is_ok());
        // Both provider.inputs (oxlint --debug files) and the eventual lint
        // call can pass names to another process. Filter before either call.
        for id in unavailable {
            self.unavailable.insert(id);
            self.inputs.insert(id, None);
        }
        if !missing.is_empty() {
            let paths: Vec<_> = missing
                .iter()
                .map(|&id| r.paths.name(id).to_owned())
                .collect();
            let given = p.inputs(&paths);
            r.prove().map_err(|e| e.off)?;
            let mut given = given?;
            for id in missing {
                self.inputs.insert(id, given.remove(r.paths.name(id)));
            }
        }
        Ok(())
    }
    pub fn key(&mut self, r: &Round, ids: &[Id]) {
        if ids.iter().any(|&id| self.whole(id)) {
            self.ensure_segment(r);
        }
        let mut keyer = LintKeyer::new(&self.basis, |path| r.blob(path).map(str::to_owned));
        for &id in ids {
            let Some(Some(inputs)) = self.inputs.get(&id) else {
                continue;
            };
            let path = r.paths.name(id);
            self.keys.entry(id).or_insert_with(|| {
                keyer.key(
                    path,
                    FileInputs {
                        config: &inputs.config,
                        whole_program: inputs.whole_program,
                    },
                    &self.segment,
                )
            });
        }
    }
    /// A lint-only addition to the closure must not silence an edit's transition.
    pub fn grown_by_lint(&self, r: &Round, prior: &str) -> bool {
        let Some(files) = &r.records.inputs else {
            return false;
        };
        let recorded: HashSet<_> = files.iter().map(|(p, _)| p).collect();
        let mut before = self.basis.clone();
        for p in &before.closure {
            if !recorded.contains(p) && !r.session.read_by_lint.contains(&r.paths.ids[p.as_str()]) {
                return false;
            }
        }
        before.closure.retain(|p| recorded.contains(p));
        before.closure.len() != self.basis.closure.len()
            && environment_of(&before, r.policy, |p| r.blob(p).map(str::to_owned)) == prior
    }
}
