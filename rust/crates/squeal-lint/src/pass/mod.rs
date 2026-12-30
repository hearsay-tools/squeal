//! One synchronous pass per tool. The caller supplies a revision snapshot, not an open
//! main-store transaction. The scheduler owns the timer indicated by `wake_at`.
mod held;
mod judge;
mod keys;
mod moment;
mod pace;
mod parts;
mod proof;
mod records;
mod rekey;
mod session;
pub(crate) mod source;
mod state;
mod types;

pub use keys::{environment_of, key_basis};
pub use moment::{release, release_lint_group, release_request};
pub use records::lint_scope;
pub(crate) use state::settings;
pub use types::*;

use crate::{core::*, provider::*, store::*};
use keys::Keys;
use records::Records;
use rusqlite::Result;
use session::Session;
use squeal_json::{Object, Value, object, to_string};
use squeal_keys::{
    files::{ObjectFormat, blob_hash},
    js::{compare_utf16, sorted_unique},
    lint::{self, holds_blob, under_modules},
};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::Arc,
};

type Id = u32;
type Set = HashSet<Id>;
#[derive(Default)]
struct Paths {
    names: Vec<Arc<str>>,
    ids: HashMap<Arc<str>, Id>,
}
impl Paths {
    fn intern(&mut self, path: &str) -> Id {
        if let Some(id) = self.ids.get(path) {
            return *id;
        }
        let id = self
            .names
            .len()
            .try_into()
            .expect("lint path table exhausted");
        let name: Arc<str> = path.into();
        self.names.push(name.clone());
        self.ids.insert(name, id);
        id
    }
    fn name(&self, id: Id) -> &str {
        &self.names[id as usize]
    }
    fn sorted(&self, set: &Set) -> Vec<Id> {
        let mut ids: Vec<_> = set.iter().copied().collect();
        ids.sort_by(|&a, &b| compare_utf16(self.name(a), self.name(b)));
        ids
    }
}

/// The caller supplies either a standalone scratch store or its own writer.
pub struct LintPass<P: LintProvider> {
    options: LintPassOptions,
    store: Storage,
    provider: P,
    paths: Paths,
    session: Session,
    pace: pace::Pace,
    retired: bool,
}
// Keep the original provider hook for standalone callers. Both routes use
// the same query and batch implementation.
enum Storage {
    Standalone(SharedLintStore),
    Writer(Arc<dyn LintBackend>),
}
impl Storage {
    fn attach(&self, p: &mut dyn LintProvider) {
        match self {
            Self::Standalone(store) => p.use_lint_store(store.clone()),
            Self::Writer(store) => p.use_lint_backend(store.clone()),
        }
    }
    fn backend(&self) -> &dyn LintBackend {
        match self {
            Self::Standalone(store) => store.as_ref(),
            Self::Writer(store) => store.as_ref(),
        }
    }
    fn read<T>(&self, query: impl FnOnce(&LintTx<'_>) -> Result<T>) -> Result<T> {
        read(self.backend(), query)
    }
    fn commit(&self, batch: LintBatch) -> Result<()> {
        if batch.is_empty() {
            return Ok(());
        }
        self.backend().commit(batch)
    }
}
impl<P: LintProvider> Drop for LintPass<P> {
    fn drop(&mut self) {
        self.close();
    }
}
impl<P: LintProvider> LintPass<P> {
    pub fn new(options: LintPassOptions, store: SharedLintStore, provider: P) -> Self {
        Self::build(options, Storage::Standalone(store), provider)
    }
    /// A caller-owned scratch writer. Only committed parts advance the pass.
    pub fn with_backend(
        options: LintPassOptions,
        store: Arc<dyn LintBackend>,
        provider: P,
    ) -> Self {
        Self::build(options, Storage::Writer(store), provider)
    }
    fn build(options: LintPassOptions, store: Storage, provider: P) -> Self {
        Self {
            options,
            store,
            provider,
            paths: Paths::default(),
            session: Session::default(),
            pace: Default::default(),
            retired: false,
        }
    }
    /// Release the thread and its reads. The shared store remains the caller's.
    pub fn close(&mut self) {
        if self.session.open {
            self.provider.close();
        }
        self.session = Session::default();
        self.paths = Paths::default();
    }
    /// Drain immediate rekeys; external waits and another revision belong to the caller.
    pub fn run(&mut self, source: &LintRevision, policy: &LintPolicy) -> Result<LintPassReport> {
        self.run_until(source, policy, || false)
    }
    /// As `run`, but yield after a part if another revision or shutdown is due.
    /// The caller can coalesce nudges, then supply the latest snapshot on the next run.
    pub fn run_until(
        &mut self,
        source: &LintRevision,
        policy: &LintPolicy,
        interrupted: impl FnMut() -> bool,
    ) -> Result<LintPassReport> {
        self.run_admitted(source, policy, interrupted, |part| {
            match (part, source.refused) {
                (LintPart::Backlog, Some(gate)) => Err(gate),
                _ => Ok(()),
            }
        })
    }
    /// Like `run_until`, with live admission instead of the snapshot's fixed
    /// refusal. The guard returned by `admit` lives through one part's commit.
    pub fn run_admitted<G>(
        &mut self,
        source: &LintRevision,
        policy: &LintPolicy,
        mut interrupted: impl FnMut() -> bool,
        mut admit: impl FnMut(LintPart) -> std::result::Result<G, LintGate>,
    ) -> Result<LintPassReport> {
        let result = self.run_inner(source, policy, &mut interrupted, &mut admit);
        if result.is_err() {
            self.close();
        }
        result
    }
    fn run_inner<G>(
        &mut self,
        source: &LintRevision,
        policy: &LintPolicy,
        interrupted: &mut dyn FnMut() -> bool,
        admit: &mut dyn FnMut(LintPart) -> std::result::Result<G, LintGate>,
    ) -> Result<LintPassReport> {
        let mut report = LintPassReport {
            revision: source.revision,
            ..Default::default()
        };
        let o = &self.options;
        if !policy.enabled || !policy.tools.contains(&o.tool) {
            if policy.enabled && !self.retired {
                records::retire(&self.store, o)?;
                self.retired = true;
            }
            self.close();
            return Ok(report);
        }
        self.retired = false;
        let mut growth = HashSet::new();
        let mut round = Round::new(
            o,
            source,
            policy,
            &self.store,
            &mut self.paths,
            &mut self.session,
        )?;
        loop {
            round.report = report;
            if !round.ready(&mut self.provider)? {
                let report = &mut round.report;
                report.untaken = report.off.is_none() && report.failed.is_none();
                return Ok(round.report);
            }
            let mut keys = Keys::new(&round);
            round.rekey(&mut self.provider, &mut keys)?;
            if round.report.failed.is_some() || round.report.untaken {
                return Ok(round.report);
            }
            round.keyed = true;
            round.moment()?;
            let grew = round.parts(
                &mut self.provider,
                &mut keys,
                &mut self.pace,
                interrupted,
                admit,
            )?;
            round.report.grew |= grew;
            if !grew || round.report.interrupted {
                return Ok(round.report);
            }
            report = round.report;
            // Avoid spinning forever on a provider alternating incompatible snapshots.
            if !growth.insert((keys.environment, keys.segment)) {
                report.wake_at = Some(source.now.saturating_add(1000));
                return Ok(report);
            }
            round = Round::new(
                o,
                source,
                policy,
                &self.store,
                &mut self.paths,
                &mut self.session,
            )?;
        }
    }
}

struct Round<'a> {
    o: &'a LintPassOptions,
    source: &'a LintRevision,
    policy: &'a LintPolicy,
    store: &'a Storage,
    paths: &'a mut Paths,
    session: &'a mut Session,
    records: Records,
    listed: HashMap<Id, &'a str>,
    outside: HashMap<Id, Option<String>>,
    changed: Set,
    first: Set,
    held: Set,
    states: HashMap<Id, LintKnownState>,
    /// The store has the keys of this revision.
    keyed: bool,
    report: LintPassReport,
}
impl<'a> Round<'a> {
    fn new(
        o: &'a LintPassOptions,
        source: &'a LintRevision,
        policy: &'a LintPolicy,
        store: &'a Storage,
        paths: &'a mut Paths,
        session: &'a mut Session,
    ) -> Result<Self> {
        let listed = source
            .files
            .iter()
            .map(|(p, b)| (paths.intern(p), b.as_str()))
            .collect();
        let records = Records::read(store, o, paths)?;
        let since = records.cursor.as_ref().map_or(source.revision, |c| c.0);
        let changed = source.after(since).map(|p| paths.intern(p)).collect();
        Ok(Self {
            o,
            source,
            policy,
            store,
            paths,
            session,
            records,
            listed,
            states: HashMap::new(),
            changed,
            first: Set::new(),
            outside: HashMap::new(),
            held: Set::new(),
            keyed: false,
            report: Default::default(),
        })
    }
    fn blob(&self, p: &str) -> Option<&str> {
        let id = self.paths.ids.get(p)?;
        self.listed
            .get(id)
            .copied()
            .or_else(|| self.outside.get(id)?.as_deref())
    }
    /// Commits what stays true as long as nothing it depends on changes, also
    /// when the revision moved meanwhile. `linted`: the files of a finished call.
    /// Without the paths the owner refuses it then: for ESLint, and for a rule
    /// that follows imports, any source can be an input.
    fn commit(&self, mut batch: LintBatch, linted: &[Id]) -> Result<()> {
        let snapshot = self.session.snapshot.as_ref();
        let known = snapshot
            .filter(|_| self.o.tool == LintTool::Oxlint && self.records.whole.is_empty())
            .map(|s| {
                let env = &s.environment;
                let mut paths: HashSet<_> = (s.declaration.config_files.iter())
                    .chain(&env.closure)
                    .chain(env.held.keys())
                    .chain(&self.session.asked)
                    .cloned()
                    .collect();
                paths.extend(linted.iter().map(|&id| self.paths.name(id).to_owned()));
                LintNeeds(paths)
            });
        batch.depends(known);
        self.store.commit(batch)
    }
    /// Asks again after a call whose input was written meanwhile and is as before.
    /// Something can write it all the time, so each pause is longer, up to 32 s.
    fn again(&mut self) {
        self.wake(1000 << self.session.written.min(5));
        self.session.written += 1;
    }
    fn wake(&mut self, ms: i64) {
        let at = self.source.now.saturating_add(ms);
        self.report.wake_at = Some(self.report.wake_at.map_or(at, |w| w.min(at)));
    }
}
