//! The listing input and the immutable, retryable writer batch.

use super::{Ledger, Record};
use crate::paths::{PathId, compare};
pub use squeal_store::repos::Trigger;
use std::{io, sync::Arc};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadState {
    /// `None` for an unborn HEAD. A failed git read must abort before staging.
    pub head: Option<String>,
    pub dirty: bool,
    /// `None` means not checked, not evidence that the merge hold can clear.
    pub unmerged: Option<Vec<PathId>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Candidate {
    pub path: PathId,
    pub ignored: bool,
    pub(super) kind: Kind,
    /// A directory came to the place of an absent file, or left it.
    pub(super) turned: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Kind {
    File,
    Seed,
    Absent,
}

impl Candidate {
    /// Re-stat even for a removal hint. The file may already be back.
    pub fn file(path: PathId) -> Self {
        Self {
            path,
            ignored: false,
            kind: Kind::File,
            turned: false,
        }
    }

    /// First discovery at startup or key expansion. Never masks a known change.
    pub fn seed(path: PathId) -> Self {
        Self {
            kind: Kind::Seed,
            ..Self::file(path)
        }
    }

    /// Authoritative absence, not merely a hint or an unreadable path.
    pub fn absent(path: PathId) -> Self {
        Self {
            kind: Kind::Absent,
            ..Self::file(path)
        }
    }

    pub fn ignored(self, ignored: bool) -> Self {
        Self { ignored, ..self }
    }
    pub(crate) fn turned(self, turned: bool) -> Self {
        Self { turned, ..self }
    }
}

#[derive(Debug)]
pub struct Batch {
    pub trigger: Trigger,
    pub created_at: i64,
    pub head: HeadState,
    pub candidates: Vec<Candidate>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Change {
    pub path: PathId,
    pub old_hash: Option<Arc<str>>,
    pub new_hash: Option<Arc<str>>,
    pub ignored: bool,
}

#[derive(Debug, PartialEq)]
pub struct Update {
    pub path: PathId,
    /// `None` deletes any stored row and marks the path absent in memory.
    pub record: Option<Record>,
    pub racy: bool,
    pub(super) moved_at: u64,
}

/// Only the delta. The base guards the ledger identity and *all* accepted
/// batches, including stat-only writes that leave the revision unchanged.
#[derive(Debug)]
#[must_use = "persist together and acknowledge, or discard and re-stage"]
pub struct Staged {
    pub(super) owner: Arc<()>,
    pub(super) base: u64,
    pub(super) next: u64,
    pub(super) number: Option<i64>,
    trigger: Trigger,
    created_at: i64,
    head: HeadState,
    pub(super) changes: Vec<Change>,
    pub(super) updates: Vec<Update>,
    pub(super) touched: Vec<PathId>,
}

impl Staged {
    pub(super) fn prepare(ledger: &Ledger, batch: Batch) -> io::Result<(Self, Vec<Candidate>)> {
        let paths = ledger.paths();
        for &path in batch.head.unmerged.iter().flatten() {
            paths.require(path)?;
        }
        let mut candidates = batch.candidates;
        for c in &candidates {
            paths.require(c.path)?;
        }
        // Stable sort after reversal keeps the last observation on a duplicate.
        candidates.reverse();
        candidates.sort_by(|a, b| {
            compare(
                paths.resolve(a.path).unwrap(),
                paths.resolve(b.path).unwrap(),
            )
        });
        candidates.dedup_by_key(|c| c.path);
        let staged = Self {
            owner: ledger.owner.clone(),
            base: ledger.epoch,
            next: ledger
                .epoch
                .checked_add(1)
                .ok_or_else(|| io::Error::other("ledger epoch exhausted"))?,
            number: None,
            trigger: batch.trigger,
            created_at: batch.created_at,
            head: batch.head,
            changes: Vec::new(),
            updates: Vec::new(),
            touched: Vec::new(),
        };
        Ok((staged, candidates))
    }

    /// Number to append, or `None` for stat-only, seed and no-op batches.
    pub fn number(&self) -> Option<i64> {
        self.number
    }
    pub fn head(&self) -> &HeadState {
        &self.head
    }
    pub fn trigger(&self) -> Trigger {
        self.trigger
    }
    pub fn created_at(&self) -> i64 {
        self.created_at
    }
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }
    pub fn updates(&self) -> &[Update] {
        &self.updates
    }
    /// Stat moved but content ended as it was. Not a racy re-read alone.
    pub fn touched(&self) -> &[PathId] {
        &self.touched
    }
}
