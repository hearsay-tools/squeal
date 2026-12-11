//! Every stored fact daemon presence is decided from (`src/core/presence/facts.ts`), each read
//! at its first use only, and once, so a view reads what its rules ask in their order: the lock
//! probe in particular runs exactly where TypeScript runs it.

use std::cell::OnceCell;
use std::path::PathBuf;

use squeal_json::JsString;
use squeal_store::repos::{DaemonRecord, WorktreeRecord};
use squeal_store::{Snapshot, StoreError};

use crate::marks::{LockMarks, StopMark, lock_file_for, read_stop_file};
use crate::probes::Probes;
use crate::stored::{self, HandoffClaim, InFlightRun, ShortHandoff, meta_key};

/// What presence is decided from, read lazily from one snapshot.
pub struct PresenceFacts<'a> {
    pub(crate) s: &'a Snapshot<'a>,
    pub(crate) worktree_id: &'a str,
    pub(crate) now: f64,
    pub(crate) row: Option<&'a WorktreeRecord>,
    /// The common dir that finds the lock of a worktree with no row (row 005-108).
    rowless_common_dir: Option<String>,
    pub(crate) probes: &'a dyn Probes,
    token: OnceCell<Option<JsString>>,
    exit_note_at: OnceCell<Option<f64>>,
    shut_down: OnceCell<bool>,
    claim: OnceCell<Option<HandoffClaim>>,
    short: OnceCell<Option<ShortHandoff>>,
    stop: OnceCell<Option<StopMark>>,
    feed_delivered: OnceCell<Option<f64>>,
    marks: OnceCell<Option<LockMarks<'a>>>,
    lock_free: OnceCell<bool>,
    in_flight: OnceCell<Vec<InFlightRun>>,
}

/// A memo whose first read may fail: the failure is not kept.
pub(crate) fn memo<T>(
    cell: &OnceCell<T>,
    read: impl FnOnce() -> Result<T, StoreError>,
) -> Result<&T, StoreError> {
    if let Some(value) = cell.get() {
        return Ok(value);
    }
    let value = read()?;
    Ok(cell.get_or_init(|| value))
}

impl<'a> PresenceFacts<'a> {
    /// `readPresenceFacts`: the facts of `worktree_id`'s daemon at `now`, its row `row`;
    /// `rowless_common_dir` finds its lock while it has no row.
    pub fn new(
        s: &'a Snapshot<'a>,
        worktree_id: &'a str,
        now: f64,
        row: Option<&'a WorktreeRecord>,
        rowless_common_dir: Option<String>,
        probes: &'a dyn Probes,
    ) -> Self {
        Self {
            s,
            worktree_id,
            now,
            row,
            rowless_common_dir,
            probes,
            token: OnceCell::new(),
            exit_note_at: OnceCell::new(),
            shut_down: OnceCell::new(),
            claim: OnceCell::new(),
            short: OnceCell::new(),
            stop: OnceCell::new(),
            feed_delivered: OnceCell::new(),
            marks: OnceCell::new(),
            lock_free: OnceCell::new(),
            in_flight: OnceCell::new(),
        }
    }

    pub fn record(&self) -> Option<&'a DaemonRecord> {
        self.row.and_then(|row| row.daemon.as_ref())
    }

    /// The last heartbeat the row records (`lastHeartbeat`).
    pub fn last_heartbeat(&self) -> Option<f64> {
        let row = self.row?;
        row.daemon
            .as_ref()
            .map(|d| d.heartbeat_at)
            .or(row.last_heartbeat_at)
            .map(|at| at as f64)
    }

    /// `daemonIncarnation` of the record: `<version>@<startedAt>#<token>`, with a token only.
    pub fn incarnation(&self) -> Result<Option<JsString>, StoreError> {
        let Some(daemon) = self.record() else {
            return Ok(None);
        };
        let token = memo(&self.token, || {
            stored::daemon_token(self.s, self.worktree_id, daemon)
        })?;
        Ok(token.as_ref().map(|token| {
            let mut text =
                JsString::from(format!("{}@{}#", daemon.squeal_version, daemon.started_at));
            text.push_js(token);
            text
        }))
    }

    /// `handoffFrom`: the incarnation, or `<version>@<startedAt>` with no token.
    pub fn handoff_from(&self, daemon: &DaemonRecord) -> Result<JsString, StoreError> {
        Ok(self
            .incarnation()?
            .unwrap_or_else(|| format!("{}@{}", daemon.squeal_version, daemon.started_at).into()))
    }

    /// The time of the note that began the recorded daemon's shutdown.
    pub fn exit_note_at(&self) -> Result<Option<f64>, StoreError> {
        memo(&self.exit_note_at, || match self.incarnation()? {
            None => Ok(None),
            Some(incarnation) => stored::exit_note_at(self.s, self.worktree_id, &incarnation),
        })
        .copied()
    }

    /// Whether the recorded daemon's shutdown began: its exit row, else its exit note.
    pub fn shut_down(&self) -> Result<bool, StoreError> {
        memo(&self.shut_down, || {
            let Some(incarnation) = self.incarnation()? else {
                return Ok(false);
            };
            let exit = self.s.meta(&meta_key("daemon-exit:", self.worktree_id))?;
            if exit.is_some_and(|exit| incarnation == *exit.as_str()) {
                return Ok(true);
            }
            Ok(self.exit_note_at()?.is_some())
        })
        .copied()
    }

    pub fn claim(&self) -> Result<Option<&HandoffClaim>, StoreError> {
        memo(&self.claim, || {
            stored::read_handoff(self.s, self.worktree_id)
        })
        .map(Option::as_ref)
    }

    pub fn short(&self) -> Result<Option<&ShortHandoff>, StoreError> {
        memo(&self.short, || {
            stored::read_short_handoff(self.s, self.worktree_id)
        })
        .map(Option::as_ref)
    }

    /// `readStop`: the mark beside the lock (the store's own lock path without one), then the
    /// legacy `meta` row.
    pub fn stop(&self) -> Result<Option<StopMark>, StoreError> {
        memo(&self.stop, || {
            let file = self.lock_file().unwrap_or_else(|| self.store_lock_file());
            match read_stop_file(&file) {
                Some(mark) => Ok(Some(mark)),
                None => stored::read_legacy_stop(self.s, self.worktree_id),
            }
        })
        .copied()
    }

    pub fn feed_delivered(&self) -> Result<Option<f64>, StoreError> {
        memo(&self.feed_delivered, || {
            stored::read_feed_delivered(self.s, self.worktree_id)
        })
        .copied()
    }

    /// The marks beside the lock; `None` with no row and no common dir to find it by.
    pub fn marks(&self) -> Option<&LockMarks<'a>> {
        self.marks
            .get_or_init(|| {
                let file = self.lock_file()?;
                Some(LockMarks::new(file, self.now, self.probes))
            })
            .as_ref()
    }

    /// `lockFree`: probed at the first call only.
    pub fn lock_free(&self) -> bool {
        *self.lock_free.get_or_init(|| {
            self.lock_file()
                .is_some_and(|file| self.probes.lock_free(&file))
        })
    }

    /// The runs with no end the recorded daemon started, oldest first.
    pub fn in_flight(&self) -> Result<&[InFlightRun], StoreError> {
        memo(&self.in_flight, || match self.record() {
            None => Ok(Vec::new()),
            Some(daemon) => stored::in_flight(self.s, self.worktree_id, daemon.started_at),
        })
        .map(Vec::as_slice)
    }

    /// `lockFileOf`: by the row's common dir, else by the rowless one.
    fn lock_file(&self) -> Option<PathBuf> {
        let common_dir = match self.row {
            Some(row) => row.common_dir.as_str(),
            None => self.rowless_common_dir.as_deref()?,
        };
        Some(lock_file_for(common_dir, self.worktree_id))
    }

    /// `stopLockFile`: the lock path by the store's own directory (`<store dir>/locks`).
    fn store_lock_file(&self) -> PathBuf {
        let dir = self
            .s
            .store()
            .parent()
            .map(PathBuf::from)
            .unwrap_or_default();
        dir.join("locks")
            .join(format!("{}.sqlite", self.worktree_id))
    }
}
