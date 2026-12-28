//! Opt-in observation for the isolated, local K1-K10 journal harness. One
//! inventory, one named edit and one terminal tier, never a history. No extra
//! runner calls, path resolution or report copies on an ordinary registration.
use super::*;
use squeal_keys::{environment::RunnerEnvironment, packages::PackageImport};
pub use squeal_wire::runner::Change;
use squeal_wire::runner::{Affected, Invalidation};
use std::sync::Arc;

mod report;
pub use report::{KitCheck, KitFile, KitRun};

/// One producer comparison. `Sent` runs only after a successful enqueue.
pub enum Confirmation {
    BeforeSend,
    Sent,
    BeforeReceive,
}

#[derive(Default)]
pub struct KitTrace {
    pub(super) confirmation: Option<Arc<dyn Fn(Confirmation) + Send + Sync>>,
    pub listed: Vec<TestFileRef>,
    pub closures: HashMap<TestFileRef, KitClosure>,
    /// Per project, including core startup observations, not just adapter files.
    pub environment_files: HashMap<String, Vec<String>>,
    pub runners: HashMap<String, RunnerEnvironment>,
    pub edit: Option<KitEdit>,
    pub(super) run: Option<KitRun>,
}

pub struct KitClosure {
    pub held: Vec<String>,
    pub keyed: Vec<String>,
    /// Raw package lookups even when no lockfile contributes to the key.
    pub imports: Vec<PackageImport>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Distance {
    Direct,
    Transitive,
    None,
}

pub struct KitEdit {
    pub path: String,
    kind: Change,
    pub before: Option<Record>,
    pub after: Option<Record>,
    /// Host replies, not the flat reverse index used to fence stale runs.
    pub invalidated: HashMap<usize, Invalidation>,
    pub impact: HashMap<usize, Affected>,
    pub environment_changed: HashSet<String>,
    native_recreated: HashSet<String>,
    pending: bool,
}

impl KitEdit {
    pub fn affected(&self, file: &TestFileRef) -> Distance {
        if self.impact.values().any(|a| a.direct.contains(file)) {
            Distance::Direct
        } else if self.impact.values().any(|a| a.transitive.contains(file)) {
            Distance::Transitive
        } else {
            Distance::None
        }
    }

    /// Require both recreation and a changed runner environment. A rekey
    /// alone (e.g. new bytes at an existing setup path) proves neither.
    pub fn recreated(&self, project: &str) -> bool {
        self.environment_changed.contains(project)
            && (self.native_recreated.contains(project)
                || self
                    .invalidated
                    .values()
                    .any(|r| r.recreated_projects.iter().any(|p| p == project)))
    }

    pub fn same_stat(&self) -> Option<bool> {
        let (a, b) = (self.before.as_ref()?.stat, self.after.as_ref()?.stat);
        Some(a.size == b.size && a.mtime_ms == b.mtime_ms)
    }
    pub fn hash_changed(&self) -> Option<bool> {
        Some(self.before.as_ref()?.hash != self.after.as_ref()?.hash)
    }
    pub(super) fn external(&self) -> bool {
        Path::new(&self.path).is_absolute()
    }
    pub(super) fn include(&self, changes: &mut Vec<InvalidatedPath>) {
        // An ignored install need not appear in the ledger delta. Forward
        // the actual fixture event too, but never an absolute install path.
        if !self.external() && !changes.iter().any(|c| c.path == self.path) {
            changes.push(InvalidatedPath {
                path: self.path.clone(),
                kind: self.kind,
            });
        }
    }
}

fn record(ledger: &Ledger, path: &str) -> Option<Record> {
    ledger
        .record(ledger.paths().lookup(path.as_bytes())?)
        .cloned()
}

impl WorktreeEngine {
    /// Enable immediately after start, before the first step of each incarnation.
    pub fn enable_kit(&mut self) {
        self.kit.get_or_insert_default();
    }

    /// Next debounce or reconciliation deadline, for synchronizing a fixture
    /// with a real native hint before a confirmation flushes it.
    pub fn kit_watch_due(&self) -> u64 {
        self.watch.due()
    }

    /// Coordinate the next comparison only. Send events run on the worker,
    /// the first receive on the owner. Neither consumes or replaces the reply.
    pub fn kit_confirmation(&mut self, hook: impl Fn(Confirmation) + Send + Sync + 'static) {
        self.kit.get_or_insert_default().confirmation = Some(Arc::new(hook));
    }

    /// Read once control is ready, with dispatch held. A subsequent inventory
    /// replaces the walks but retains the last named edit until the next edit.
    pub fn kit(&self) -> &KitTrace {
        self.kit
            .as_deref()
            .expect("call enable_kit before stepping")
    }

    /// After actually writing the fixture, report its add/change and reconcile.
    /// Absolute (external) installs recheck only. Drive through inventory ack
    /// before inspecting the edit. Keep dispatch held until reach is scored.
    pub fn kit_edit(&mut self, path: &str, kind: Change) -> io::Result<()> {
        let c = self.control();
        if !c.ready || c.running || c.quiet || self.remote().is_some() {
            return Err(io::Error::other("kit edit requires ready idle local hosts"));
        }
        if !Path::new(path).is_absolute() {
            crate::paths::validate(path.as_bytes())?;
        }
        let kit = self
            .kit
            .as_mut()
            .ok_or_else(|| io::Error::other("kit not enabled"))?;
        kit.edit = Some(KitEdit {
            path: path.into(),
            kind,
            before: record(&self.ledger, path),
            after: None,
            invalidated: HashMap::new(),
            impact: HashMap::new(),
            environment_changed: HashSet::new(),
            native_recreated: HashSet::new(),
            pending: true,
        });
        self.reconcile();
        Ok(())
    }

    /// Borrow the terminal reply during Write::Results, before any journal
    /// ack. No evidence is synthesized when a host is lost.
    pub fn pending_kit_report(&self) -> Option<&Value> {
        self.kit.as_ref()?;
        self.outcomes.pending()?;
        self.flights.first()?.report.as_ref()
    }

    /// Drain after each result ack, including when a play spans multiple tiers.
    pub fn take_kit_run(&mut self) -> Option<KitRun> {
        self.kit.as_mut()?.run.take()
    }
}

impl KitTrace {
    pub(super) fn pending(&mut self) -> Option<&mut KitEdit> {
        self.edit.as_mut().filter(|e| e.pending)
    }
    pub(super) fn capture(
        &mut self,
        ledger: &Ledger,
        scan: &Scan,
        index: &Index,
        old: &Inventory,
    ) -> io::Result<()> {
        let mut closures = HashMap::new();
        let mut listed = vec![];
        for c in &scan.closures {
            let f = &c.test_file;
            let key = index
                .get(ledger, f)
                .ok_or_else(|| io::Error::other(format!("missing kit key for {f:?}")))?;
            listed.push(f.clone());
            closures.insert(
                f.clone(),
                KitClosure {
                    held: c.own_paths(),
                    keyed: key.closure_paths(ledger)?,
                    imports: c
                        .packages
                        .as_ref()
                        .map(|p| p.imports.clone())
                        .unwrap_or_default(),
                },
            );
        }
        self.environment_files = index
            .projects
            .iter()
            .map(|(name, p)| Ok((name.clone(), p.walk_files(ledger)?)))
            .collect::<io::Result<_>>()?;
        if let Some(edit) = self.edit.as_mut().filter(|e| e.pending) {
            edit.after = record(ledger, &edit.path);
            for env in &scan.environments {
                let r = &env.runner;
                let project = &r.project;
                if self.runners.get(project).is_some_and(|p| {
                    p.resolved_config != r.resolved_config
                        || p.files != r.files
                        || p.runner_version != r.runner_version
                        || p.adapter_version != r.adapter_version
                        || p.runner_name != r.runner_name
                }) {
                    edit.environment_changed.insert(project.clone());
                }
                // Native discovery installs a new selected pytest environment.
                // Compare actual producer selections, never an index reader hit.
                if let Some(previous) = old.selection(project)
                    && let Some(next) = scan
                        .admissions
                        .get(project)
                        .and_then(|a| a.local_selection())
                    && previous != next
                {
                    edit.native_recreated.insert(project.clone());
                }
            }
            edit.pending = false;
        }
        self.runners = scan
            .environments
            .iter()
            .map(|e| (e.runner.project.clone(), e.runner.clone()))
            .collect();
        self.listed = listed;
        self.closures = closures;
        Ok(())
    }
}
