//! Incremental complexity pass over a worktree's revision feed. The caller supplies
//! file hashes and git provenance; file reads and counting run outside write locks.
mod blobs;
mod judge;
pub use judge::overlaps;
mod meta;
mod shelf;
mod snapshot;
mod stage;
use crate::{
    count::{COUNTER_VERSION, FileCount, Language},
    store::{CodeCheck, CodeFile, Store},
};
use rusqlite::{Error, Result};
pub use shelf::{Shelf, Shelved};
pub use snapshot::{Cursor, Plan, Snapshot};
use squeal_json::{JsString, Value, object};
use squeal_keys::files::{ObjectFormat, blob_hash};
use squeal_policy::InputMatcher;
pub use stage::Batch;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

#[derive(Debug, Clone)]
pub struct Policy {
    pub threshold: i64,
    pub max_file_bytes: i64,
    pub include: Vec<JsString>,
    pub exclude: Vec<JsString>,
    pub coverage_exclude: Vec<JsString>,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            threshold: 20,
            max_file_bytes: 524_288,
            include: vec!["**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs,py}".into()],
            exclude: ["**/dist/**", "**/build/**", "**/vendor/**", "**/*.min.js"]
                .map(Into::into)
                .to_vec(),
            coverage_exclude: vec![],
        }
    }
}
fn matcher(globs: &[JsString]) -> Result<InputMatcher> {
    InputMatcher::new(globs)
        .map_err(|s| Error::InvalidParameterName(s.to_string_lossy().into_owned()))
}
#[derive(Debug, Clone)]
pub struct Source {
    pub blob: String,
    pub size: i64,
    pub ignored: bool,
}
impl Source {
    pub fn bytes(bytes: &[u8], format: ObjectFormat) -> Self {
        Self {
            blob: blob_hash(bytes, format),
            size: bytes.len() as i64,
            ignored: false,
        }
    }
}
/// A non-following reader must report symlinks/non-regular files as `Link`,
/// disk races as `Moved`. A counter failure, unlike a parse error, spends a retry.
pub enum Read {
    Bytes(Vec<u8>),
    Link,
    Moved,
    Failed(String),
}
#[derive(Debug, PartialEq)]
pub struct Report {
    pub revision: i64,
    pub mode: &'static str,
    pub files: usize,
    /// Had no count when the pass began and has one now.
    pub counted: usize,
    pub transitions: usize,
    pub moves: Vec<(CodeCheck, CodeCheck)>,
    pub removed: Vec<CodeCheck>,
    pub edited: Vec<CodeCheck>,
    pub retry_at: Option<i64>,
}

/// A cleanup failure carries the committed report, including any counter wake.
/// Never replay publication for that error. The next staged round clears leftovers.
#[derive(Debug)]
pub enum RunError {
    Pass(Error),
    Cleanup { report: Box<Report>, source: Error },
}
impl From<Error> for RunError {
    fn from(error: Error) -> Self {
        Self::Pass(error)
    }
}
impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pass(error) => error.fmt(f),
            Self::Cleanup { report, source } => {
                write!(
                    f,
                    "revision {} published, cleanup failed: {source}",
                    report.revision
                )
            }
        }
    }
}
impl std::error::Error for RunError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Pass(source) | Self::Cleanup { source, .. } => Some(source),
        }
    }
}

type Id = u32;
#[derive(Default)]
struct Paths {
    index: HashMap<Arc<str>, Id>,
    names: Vec<Arc<str>>,
}
impl Paths {
    fn intern(&mut self, path: &str) -> Id {
        if let Some(id) = self.index.get(path) {
            return *id;
        }
        let id = Id::try_from(self.names.len()).expect("worktree path table exhausted");
        let name: Arc<str> = path.into();
        self.names.push(name.clone());
        self.index.insert(name, id);
        id
    }
    fn get(&self, id: Id) -> &str {
        &self.names[id as usize]
    }
}
/// One persistent path table per worktree. Load a full source snapshot on startup,
/// then update only changed paths (including deletions) before each `run`.
pub struct Pass {
    w: String,
    format: ObjectFormat,
    paths: Paths,
    sources: HashMap<Id, Source>,
    changed: HashMap<Id, i64>,
    committed: HashSet<Id>,
    retry: HashSet<Id>,
    started: bool,
    /// Counts were stored that no published pass has told of.
    shelved: bool,
    pub part_files: usize,
    pub switched_on: bool,
}
struct Entry {
    id: Id,
    file: Option<CodeFile>,
    count: Option<Arc<FileCount>>,
    quiet: bool,
    edited_under: Option<i64>,
    skipped: bool,
}
struct Round<'a> {
    db: snapshot::Rows,
    policy: &'a Policy,
    revision: i64,
    at: i64,
    mode: &'static str,
}
impl Round<'_> {
    fn cursor(&self) -> Value {
        let p = self.policy;
        object! {
            "revision" => self.revision,
            "threshold" => p.threshold,
            "include" => &p.include,
            "exclude" => &p.exclude,
            "maxFileBytes" => p.max_file_bytes,
            "rules" => 2_i64,
            "counterVersion" => COUNTER_VERSION
        }
    }
}
impl Pass {
    pub fn new(worktree: &str, format: ObjectFormat) -> Self {
        Self {
            w: worktree.into(),
            format,
            paths: Paths::default(),
            sources: HashMap::new(),
            changed: HashMap::new(),
            committed: HashSet::new(),
            retry: HashSet::new(),
            started: false,
            shelved: false,
            part_files: 32,
            switched_on: false,
        }
    }
    /// Replace the hash-index entry. `revision` is the path's own last change.
    pub fn update(&mut self, path: &str, source: Option<Source>, revision: i64) {
        let id = self.paths.intern(path);
        if let Some(s) = source {
            self.sources.insert(id, s);
        } else {
            self.sources.remove(&id);
        }
        self.changed.insert(id, revision);
        self.committed.remove(&id);
    }
    /// The git probe outside this pass found the current blob (or deletion) at the moved HEAD.
    pub fn committed(&mut self, path: &str) {
        self.committed.insert(self.paths.intern(path));
    }
    pub fn run(
        &mut self,
        db: &Store,
        policy: &Policy,
        revision: i64,
        at: i64,
        read: impl FnMut(&str) -> Read,
    ) -> Result<Option<Report>, RunError> {
        let cursor = db.snapshot(|tx| self.read(tx))?;
        let plan = self.plan(cursor, policy, revision, at)?;
        let inputs = db.snapshot(|tx| plan.read(tx))?;
        let Some(batch) = inputs.compute(read, &mut &*db)? else {
            return Ok(None);
        };
        batch.commit_publication(db)?;
        self.ack(&batch);
        if let Err(source) = batch.cleanup_reserved(db) {
            return Err(RunError::Cleanup {
                report: Box::new(batch.report),
                source,
            });
        }
        Ok(Some(batch.report))
    }
    /// Call once when the writer confirms publication, before any cleanup job.
    /// Keep updates that arrived while this job was in flight.
    pub fn ack(&mut self, batch: &Batch) {
        self.retry.clone_from(&batch.retry);
        self.started = true;
        self.shelved = false;
        self.switched_on = false;
        self.changed.retain(|_, rev| *rev > batch.report.revision);
        self.committed.retain(|id| self.changed.contains_key(id));
    }
    fn entries(&self, r: &Round, ids: &HashSet<Id>) -> Result<Vec<Entry>> {
        let include = matcher(&r.policy.include)?;
        let exclude = matcher(&r.policy.exclude)?;
        let mut entries = Vec::new();
        for &id in ids {
            let path = self.paths.get(id);
            let file = self
                .sources
                .get(&id)
                .zip(Language::of(path))
                .filter(|(s, _)| {
                    !s.ignored
                        && !path.split('/').any(|p| p == "node_modules")
                        && include.matches(path)
                        && !exclude.matches(path)
                })
                .map(|(s, lang)| CodeFile {
                    path: path.into(),
                    language: lang.as_str().into(),
                    blob: s.blob.clone(),
                    size: s.size,
                    too_big: s.size > r.policy.max_file_bytes,
                    counter_version: COUNTER_VERSION,
                    revision: r.revision,
                });
            entries.push(Entry {
                id,
                file,
                count: None,
                quiet: r.mode != "edit",
                edited_under: None,
                skipped: false,
            });
        }
        Ok(entries)
    }
}
