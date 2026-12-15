//! One synchronous pass per tool. The caller supplies a revision snapshot, not an open
//! main-store transaction. The scheduler owns the timer indicated by `wake_at`.
mod held;
mod judge;
mod keys;
mod moment;
mod parts;
mod records;
mod rekey;
mod session;
mod state;
mod types;

pub use keys::{environment_of, key_basis};
pub use moment::{release, release_lint_group, release_request};
pub use records::lint_scope;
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
    fs,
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

/// The pass never locates a store. Only a supplied scratch connection is used.
pub struct LintPass<P: LintProvider> {
    options: LintPassOptions,
    store: SharedLintStore,
    provider: P,
    paths: Paths,
    session: Session,
    retired: bool,
}
fn lock(store: &SharedLintStore) -> Result<std::sync::MutexGuard<'_, LintStore>> {
    store.lock().map_err(|_| rusqlite::Error::InvalidQuery)
}
impl<P: LintProvider> Drop for LintPass<P> {
    fn drop(&mut self) {
        self.close();
    }
}
impl<P: LintProvider> LintPass<P> {
    pub fn new(options: LintPassOptions, store: SharedLintStore, provider: P) -> Self {
        Self {
            options,
            store,
            provider,
            paths: Paths::default(),
            session: Session::default(),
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
        mut interrupted: impl FnMut() -> bool,
    ) -> Result<LintPassReport> {
        let result = self.run_inner(source, policy, &mut interrupted);
        if result.is_err() {
            self.close();
        }
        result
    }
    fn run_inner(
        &mut self,
        source: &LintRevision,
        policy: &LintPolicy,
        interrupted: &mut dyn FnMut() -> bool,
    ) -> Result<LintPassReport> {
        let mut report = LintPassReport {
            revision: source.revision,
            ..Default::default()
        };
        let o = &self.options;
        if !policy.enabled || !policy.tools.contains(&o.tool) {
            if policy.enabled && !self.retired {
                records::retire(&*lock(&self.store)?, o)?;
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
                return Ok(round.report);
            }
            let mut keys = Keys::new(&round);
            round.rekey(&mut self.provider, &mut keys)?;
            round.moment()?;
            let grew = round.parts(&mut self.provider, &mut keys, interrupted)?;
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
    store: &'a SharedLintStore,
    paths: &'a mut Paths,
    session: &'a mut Session,
    records: Records,
    listed: HashMap<Id, &'a str>,
    outside: HashMap<Id, Option<String>>,
    changed: Set,
    first: Set,
    held: Set,
    states: HashMap<Id, LintKnownState>,
    report: LintPassReport,
}
impl<'a> Round<'a> {
    fn new(
        o: &'a LintPassOptions,
        source: &'a LintRevision,
        policy: &'a LintPolicy,
        store: &'a SharedLintStore,
        paths: &'a mut Paths,
        session: &'a mut Session,
    ) -> Result<Self> {
        let listed = source
            .files
            .iter()
            .map(|(p, b)| (paths.intern(p), b.as_str()))
            .collect();
        let records = {
            let db = lock(store)?;
            db.read(|| Records::read(&db, o, paths))?
        };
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
    fn wake(&mut self, ms: i64) {
        let at = self.source.now.saturating_add(ms);
        self.report.wake_at = Some(self.report.wake_at.map_or(at, |w| w.min(at)));
    }
}
