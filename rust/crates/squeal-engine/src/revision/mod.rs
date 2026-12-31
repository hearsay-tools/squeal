//! Worktree-local content ledger. Stage without mutation, accept only after
//! the writer commits the revision and stat updates together.

mod batch;
mod disk;
mod observe;

pub use batch::{Batch, Candidate, Change, HeadState, Staged, Trigger, Update};
pub use disk::Disk;
#[cfg(test)]
pub(crate) use disk::OPENS;
pub(crate) use disk::{down, hash_outside, hint_blob};
pub use observe::{FileStat, Record, Source};

use crate::paths::{PathId, PathTable};
use batch::Kind;
use observe::{Observation, observe};
use std::{
    collections::HashMap,
    ffi::OsStr,
    io,
    os::unix::ffi::OsStrExt,
    sync::{Arc, OnceLock},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Content<'a> {
    Unknown,
    Absent,
    Present(&'a str),
}

struct Entry {
    record: Option<Record>,
    verified: bool,
    racy: bool,
    moved_at: u64,
}

impl Entry {
    fn trusted(&self) -> Option<&Record> {
        self.record.as_ref().filter(|_| self.verified && !self.racy)
    }

    fn restored(record: Option<Record>) -> Self {
        Self {
            record,
            verified: false,
            racy: false,
            moved_at: 0,
        }
    }
}

#[cfg(test)]
thread_local! {pub(crate) static CANDIDATES: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};}

#[derive(Default)]
pub struct Ledger {
    paths: PathTable,
    entries: HashMap<PathId, Entry>,
    number: i64,
    head: Option<HeadState>,
    owner: Arc<()>,
    epoch: u64,
    /// `rows_digest`, until a record moves.
    digest: OnceLock<[u8; 32]>,
}

impl Ledger {
    /// Seed from one snapshot of this worktree's latest revision and file_hashes.
    /// Racy marks don't persist. Compare to the old bytes but recheck every
    /// restored file before using it as current, even with an equal stat.
    pub fn restore<P: AsRef<[u8]>>(
        number: i64,
        rows: impl IntoIterator<Item = (P, Record)>,
    ) -> io::Result<Self> {
        if number < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "negative revision",
            ));
        }
        let mut ledger = Self {
            number,
            ..Self::default()
        };
        for (path, record) in rows {
            let id = ledger.intern(path.as_ref())?;
            let entry = Entry::restored(Some(record));
            if ledger.entries.insert(id, entry).is_some() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("duplicate file_hashes row for {id:?}"),
                ));
            }
        }
        Ok(ledger)
    }

    // A row proves prior presence. Only prior exact membership AND the
    // complete matching row set can prove absence. Neither is current yet.
    pub(crate) fn restore_exact(
        number: i64,
        rows: Vec<(Vec<u8>, Record)>,
        names: Vec<Vec<u8>>,
    ) -> io::Result<Self> {
        let mut ledger = Self::restore(number, rows)?;
        for name in names {
            let id = ledger.intern(&name)?;
            ledger
                .entries
                .entry(id)
                .or_insert_with(|| Entry::restored(None));
        }
        Ok(ledger)
    }

    // Path ids are append-only for the lifetime of this ledger, not the
    // allocation address of its (movable) path table.
    pub(crate) fn owner(&self) -> &Arc<()> {
        &self.owner
    }

    pub fn paths(&self) -> &PathTable {
        &self.paths
    }
    pub fn intern(&mut self, name: &[u8]) -> io::Result<PathId> {
        self.paths.intern(name)
    }
    pub fn number(&self) -> i64 {
        self.number
    }
    pub fn head(&self) -> Option<&HeadState> {
        self.head.as_ref()
    }
    /// Includes unverified restart rows, for the initial reconciliation.
    pub fn present(&self) -> impl Iterator<Item = PathId> + '_ {
        self.entries
            .iter()
            .filter_map(|(&id, e)| e.record.as_ref().map(|_| id))
    }
    /// What a restart restored, present or absent, that no pass has looked at.
    pub(crate) fn unverified(&self) -> impl Iterator<Item = PathId> + '_ {
        let entries = self.entries.iter();
        entries.filter(|(_, e)| !e.verified).map(|(&id, _)| id)
    }
    /// Last stored stat, including on restart. Use `hash` for current evidence.
    pub fn record(&self, path: PathId) -> Option<&Record> {
        self.entries.get(&path)?.record.as_ref()
    }
    pub fn hash(&self, path: PathId) -> Content<'_> {
        match self.entries.get(&path) {
            Some(e) if e.verified => e
                .record
                .as_ref()
                .map_or(Content::Absent, |r| Content::Present(&r.hash)),
            _ => Content::Unknown,
        }
    }

    /// The caller found none of these names on disk, and the ledger has no file
    /// at them. It is a first look like that of a pass, so it comes after each
    /// run of before. No pass may be under way (032-1220).
    pub(crate) fn note_absent(&mut self, names: &[PathId]) -> io::Result<()> {
        let next = self.epoch.checked_add(1);
        let next = next.ok_or_else(|| io::Error::other("epochs exhausted"))?;
        for &path in names {
            if self.hash(path) != Content::Unknown {
                continue;
            }
            let entry = Entry {
                record: None,
                verified: true,
                racy: false,
                moved_at: next,
            };
            let old = self.entries.insert(path, entry);
            debug_assert!(old.is_none_or(|e| e.record.is_none()));
        }
        self.epoch = next;
        Ok(())
    }

    /// Capture once per run. Compare only the ids of its inputs with `moved_at`.
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    /// Last accepted content change, initial observation or touch, even on a revert.
    pub fn moved_at(&self, path: PathId) -> Option<u64> {
        self.entries
            .get(&path)
            .filter(|e| e.verified)
            .map(|e| e.moved_at)
    }

    /// The caller's one digest of the names and records of `present`. An epoch
    /// also moves with a pass that found nothing new (032-1307).
    pub fn rows_digest(&self, make: impl FnOnce() -> [u8; 32]) -> [u8; 32] {
        *self.digest.get_or_init(make)
    }

    pub fn stage(&self, source: &mut impl Source, batch: Batch) -> io::Result<Staged> {
        self.stage_inspected(source, batch, &HashMap::new())
    }

    /// A unique live candidate can bypass sorting and staging if `observe`
    /// would return Reused. No shortcut for absent or non-file entries.
    pub(crate) fn reuses(&self, path: PathId, stat: FileStat) -> bool {
        observe::reusable(self.entries.get(&path).and_then(Entry::trusted), stat)
    }

    /// Only live leaf stats from this listing pass. Missing and non-file
    /// entries still go through Source::stat; a hint never proves absence.
    pub(crate) fn stage_inspected(
        &self,
        source: &mut impl Source,
        batch: Batch,
        inspected: &HashMap<PathId, FileStat>,
    ) -> io::Result<Staged> {
        #[cfg(test)]
        CANDIDATES.set(CANDIDATES.get() + batch.candidates.len());
        let (mut staged, candidates) = Staged::prepare(self, batch)?;
        for candidate in candidates {
            let path = self.paths.require(candidate.path)?;
            let cached = self.entries.get(&candidate.path);
            let observation = if candidate.kind == Kind::Absent {
                Observation::Absent
            } else {
                let trusted = cached.and_then(Entry::trusted);
                observe(
                    source,
                    path,
                    trusted,
                    inspected.get(&candidate.path).copied(),
                )
                .map_err(|e| {
                    io::Error::new(
                        e.kind(),
                        format!(
                            "reconcile {:?} at revision {}: {e}",
                            OsStr::from_bytes(path),
                            self.number
                        ),
                    )
                })?
            };
            staged.diff(candidate, cached, observation);
        }
        if !staged.changes.is_empty() {
            staged.number = Some(
                self.number
                    .checked_add(1)
                    .ok_or_else(|| io::Error::other("revision exhausted"))?,
            );
        }
        Ok(staged)
    }

    /// Acknowledge one previously staged batch after external success.
    pub fn accept(&mut self, staged: Staged) -> io::Result<()> {
        self.apply(&staged, |_| Ok(()))
    }

    /// Check the base *before* offering a write. On failure both ledger and
    /// stage are unchanged. The callback must succeed only on atomic commit.
    pub fn apply(
        &mut self,
        staged: &Staged,
        write: impl FnOnce(&Staged) -> io::Result<()>,
    ) -> io::Result<()> {
        if !Arc::ptr_eq(&staged.owner, &self.owner) || staged.base != self.epoch {
            return Err(io::Error::other("foreign or stale revision batch"));
        }
        write(staged)?;
        for update in staged.updates() {
            let old = self.entries.insert(
                update.path,
                Entry {
                    record: update.record.clone(),
                    verified: true,
                    racy: update.racy,
                    moved_at: update.moved_at,
                },
            );
            if old.and_then(|e| e.record) != update.record {
                self.digest.take();
            }
        }
        self.head = Some(staged.head().clone());
        self.number = staged.number().unwrap_or(self.number);
        self.epoch = staged.next;
        Ok(())
    }
}

impl Staged {
    fn diff(&mut self, candidate: Candidate, cached: Option<&Entry>, observation: Observation) {
        let path = candidate.path;
        let old = cached.and_then(|e| e.record.as_ref());
        let (record, racy) = match observation {
            Observation::Reused => return,
            Observation::Absent
                if cached.is_some_and(|e| e.verified) && old.is_none() && !candidate.turned =>
            {
                return;
            }
            Observation::Absent => (None, false),
            Observation::Set(record, racy) => (Some(record), racy),
        };
        let new = record.as_ref();
        let changed = old.map(|r| &r.hash) != new.map(|r| &r.hash);
        let touched = !changed
            && match old.zip(new) {
                Some((a, b)) => a.stat != b.stat || a.stat.ctime_ms < 0.0,
                None => candidate.turned && cached.is_some_and(|e| e.verified),
            };
        let initial_seed = cached.is_none() && candidate.kind == Kind::Seed;
        if changed && !initial_seed {
            self.changes.push(Change {
                path,
                old_hash: old.map(|r| r.hash.clone()),
                new_hash: new.map(|r| r.hash.clone()),
                ignored: candidate.ignored,
            });
        } else if touched {
            self.touched.push(path);
        }
        self.updates.push(Update {
            path,
            record,
            racy,
            moved_at: match cached {
                Some(e) if e.verified && !changed && !touched => e.moved_at,
                _ => self.next,
            },
        });
    }
}
