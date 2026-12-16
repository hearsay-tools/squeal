//! Incremental complexity pass over a worktree's revision feed. The caller supplies
//! file hashes and git provenance; file reads and counting run outside write locks.
mod blobs;
mod judge;
pub use judge::overlaps;
mod meta;
mod stage;
use crate::{
    count::{COUNTER_VERSION, FileCount, Language},
    store::{CodeCheck, CodeFile, Store},
};
use rusqlite::{Error, Result};
use squeal_json::{JsString, Value, object};
use squeal_keys::{
    files::{ObjectFormat, blob_hash},
    js::compare_utf16,
};
use squeal_policy::InputMatcher;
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
#[derive(Debug)]
pub struct Report {
    pub revision: i64,
    pub mode: &'static str,
    pub files: usize,
    pub counted: usize,
    pub transitions: usize,
    pub moves: Vec<(CodeCheck, CodeCheck)>,
    pub removed: Vec<CodeCheck>,
    pub edited: Vec<CodeCheck>,
    pub retry_at: Option<i64>,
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
    db: &'a Store,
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
    ) -> Result<Option<Report>> {
        let mut round = Round {
            db,
            policy,
            revision,
            at,
            mode: "edit",
        };
        let previous = meta::get(db, "pass", &self.w)?;
        round.mode = meta::mode(&previous, &round.cursor(), self.switched_on);
        let since = previous["revision"].as_i64().unwrap_or(-1);
        let mut meta = meta::Meta::read(self, &round)?;
        let due = meta.due(self, &round)?;
        if round.mode == "edit" && since == revision && self.retry.is_empty() && due.is_empty() {
            return Ok(None);
        }
        let mut entries = self.plan(&round, since, due)?;
        db.write(|_| {
            meta.big_files(self, &round, &entries, since)?;
            for entry in &entries {
                if let Some(file) = &entry.file {
                    db.put_file(&self.w, file)?;
                } else {
                    db.remove_file(&self.w, self.paths.get(entry.id))?;
                }
            }
            Ok(())
        })?;
        let mut retry = HashSet::new();
        let counted =
            blobs::count_missing(self, &round, &mut entries, &mut meta, &mut retry, read)?;
        let files = entries.len();
        entries.retain(|e| !e.skipped);
        for e in &mut entries {
            meta.judged(self, &round, e);
        }
        let judged = judge::judge(self, &round, &entries)?;
        stage::commit(self, &round, &judged, files, counted, &meta)?;
        self.retry = retry;
        self.started = true;
        self.switched_on = false;
        self.changed.clear();
        self.committed.clear();
        Ok(Some(Report {
            revision,
            mode: round.mode,
            files,
            counted,
            transitions: judged.transitions.len() - judged.coverage_removals,
            moves: judged.moves,
            removed: judged.removed,
            edited: judged.edited,
            retry_at: meta.next_retry(),
        }))
    }
    fn plan(&mut self, r: &Round, since: i64, due: Vec<Id>) -> Result<Vec<Entry>> {
        let include = matcher(&r.policy.include)?;
        let exclude = matcher(&r.policy.exclude)?;
        let ids: HashSet<Id> = if r.mode == "edit" {
            self.changed
                .iter()
                .filter_map(|(&k, &rev)| (rev > since).then_some(k))
                .chain(self.retry.iter().copied())
                .chain(due)
                .collect()
        } else {
            self.sources
                .keys()
                .copied()
                .chain(
                    r.db.files(&self.w)?
                        .iter()
                        .map(|f| self.paths.intern(&f.path)),
                )
                .collect()
        };
        let mut entries = Vec::new();
        for id in ids {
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
            if file.is_none() && r.db.file(&self.w, path)?.is_none() {
                continue;
            }
            entries.push(Entry {
                id,
                file,
                count: None,
                quiet: r.mode != "edit",
                edited_under: None,
                skipped: false,
            });
        }
        entries.sort_by(|a, b| compare_utf16(self.paths.get(a.id), self.paths.get(b.id)));
        Ok(entries)
    }
}
