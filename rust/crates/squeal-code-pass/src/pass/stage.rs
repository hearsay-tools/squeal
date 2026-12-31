//! Counts and reserved recount rows may be staged in bounded writer jobs. Only
//! publication changes the worktree's file index, states, history and cursor.
use super::{Id, Pass, Report, Round, judge::Judged, matcher, meta::Meta};
use crate::store::{
    CodeFile, CodeState, CountRow, Measure, Metadata, Recount, Store, StoreTx, Transition,
};
use rusqlite::{Result, Transaction};
use std::collections::HashSet;

/// Immutable and replayable after a proven rollback. For large rounds submit
/// stage indices in order, then publish. Never acknowledge a failed ticket.
pub struct Batch {
    worktree: String,
    recount: Recount,
    at: i64,
    limit: usize,
    counts: Vec<CountRow>,
    pub(super) files: Vec<CodeFile>,
    gone: Vec<String>,
    excluded: HashSet<String>,
    states: Vec<CodeState>,
    transitions: Vec<Transition>,
    updates: Metadata,
    conditional: Option<String>,
    pub(super) retry: HashSet<Id>,
    pub(super) report: Report,
    /// No pass of this worktree is published.
    pub(super) fresh: bool,
}
const COUNT_LIMIT: usize = 200;
impl Batch {
    pub(super) fn new(
        p: &Pass,
        r: &Round,
        j: Judged,
        files: usize,
        counts: Vec<CountRow>,
        meta: &Meta,
        recount: Recount,
    ) -> Result<Self> {
        let exclude = matcher(&r.policy.coverage_exclude)?;
        let excluded = j
            .moves
            .iter()
            .map(|(_, to)| &to.path)
            .filter(|path| {
                exclude.matches(path)
                    && !r
                        .db
                        .states(path)
                        .iter()
                        .any(|s| s.measure != Measure::Complexity)
            })
            .cloned()
            .collect();
        let (updates, conditional) = meta.finish(p, r, counts.len());
        Ok(Self {
            worktree: p.w.clone(),
            recount,
            at: r.at,
            limit: p.part_files.max(1),
            files: Vec::new(),
            retry: HashSet::new(),
            fresh: false,
            gone: j
                .gone_files
                .into_iter()
                .map(|id| p.paths.get(id).into())
                .collect(),
            excluded,
            report: Report {
                revision: r.revision,
                mode: r.mode,
                files,
                counted: counts.len(),
                transitions: j.transitions.len() - j.coverage_removals,
                moves: j.moves,
                removed: j.removed,
                edited: j.edited,
                retry_at: meta.next_retry(),
            },
            counts,
            states: j.states,
            transitions: j.transitions,
            updates,
            conditional,
        })
    }
    pub fn report(&self) -> &Report {
        &self.report
    }
    /// A disk race (Read::Moved or mismatched bytes) did not spend the counter
    /// retry budget. Refresh inputs and retry even without a new revision. For
    /// counter failures schedule the separate `report().retry_at` deadline.
    pub fn needs_refresh(&self) -> bool {
        !self.retry.is_empty()
    }
    fn staged(&self) -> bool {
        self.report.mode != "edit" || self.report.files > self.limit
    }
    // A first fill has the file rows in memory already. Write them once
    // with the cursor, not also under the recount key (032-1156).
    fn staged_files(&self) -> &[CodeFile] {
        if self.report.mode == "first" {
            &[]
        } else {
            &self.files
        }
    }
    // The limit counts files, but a file can have many function states.
    // On first fill, group these like counts instead of committing every
    // 32 states and rewriting the same check and blob index pages.
    fn state_limit(&self) -> usize {
        if self.report.mode == "first" {
            COUNT_LIMIT
        } else {
            self.limit
        }
    }
    // Also cover a replay from stage zero after the last job rolled back.
    // Files and states upsert, but repeating an append would duplicate history.
    fn resets(&self) -> usize {
        self.recount
            .reset
            .max(Recount::chunks(self.transitions.len()))
    }
    /// Number of bounded jobs before the final swap. Serialize these for a worktree.
    pub fn stages(&self) -> usize {
        let counts = self.counts.len().div_ceil(COUNT_LIMIT);
        if !self.staged() {
            return counts;
        }
        counts
            + self.resets()
            + self.staged_files().len().div_ceil(self.limit)
            + self.states.len().div_ceil(self.state_limit())
            + self.report.edited.len().div_ceil(self.limit)
            + self.transitions.len().div_ceil(self.limit)
    }
    /// Apply one staging job, without starting or finishing the transaction.
    pub fn stage(&self, tx: &Transaction<'_>, index: usize) -> Result<()> {
        let db = StoreTx::new(tx);
        if index >= self.stages() {
            return Err(rusqlite::Error::InvalidParameterName(format!(
                "stage {index}"
            )));
        }
        if let Some(counts) = self.counts.chunks(COUNT_LIMIT).nth(index) {
            for count in counts {
                db.insert_count(count, self.at)?;
            }
            return Ok(());
        }
        let key = if self.fresh {
            &self.worktree
        } else {
            &self.recount.key
        };
        let mut i = index - self.counts.len().div_ceil(COUNT_LIMIT);
        if i < self.resets() {
            return self.recount.clear(tx);
        }
        i -= self.resets();
        if let Some(files) = self.staged_files().chunks(self.limit).nth(i) {
            for f in files {
                db.put_file(key, f)?;
            }
            return Ok(());
        }
        i -= self.staged_files().len().div_ceil(self.limit);
        if let Some(states) = self.states.chunks(self.state_limit()).nth(i) {
            for state in states {
                db.put_state(key, state)?;
            }
            return Ok(());
        }
        i -= self.states.len().div_ceil(self.state_limit());
        if let Some(edits) = self.report.edited.chunks(self.limit).nth(i) {
            for c in edits {
                db.mark_edit(key, c, Measure::Complexity, self.report.revision, self.at)?;
            }
            return Ok(());
        }
        i -= self.report.edited.len().div_ceil(self.limit);
        for t in self.transitions.chunks(self.limit).nth(i).unwrap() {
            db.append(key, t)?;
        }
        Ok(())
    }
    /// After every stage commits, publish the entire revision in one writer job.
    pub fn publish(&self, tx: &Transaction<'_>) -> Result<()> {
        let db = StoreTx::new(tx);
        let w = &self.worktree;
        let key = &self.recount.key;
        if self.staged() && self.report.mode != "first" {
            self.recount
                .check("files", db.adopt_files(w, key)?, self.files.len())?;
        } else {
            for f in &self.files {
                db.put_file(w, f)?;
            }
        }
        for path in &self.gone {
            db.remove_file(w, path)?;
        }
        for (from, to) in &self.report.moves {
            db.move_check(w, from, to)?;
            if self.excluded.contains(&to.path) {
                for m in [Measure::Crap, Measure::Uncovered] {
                    db.remove_measure(w, m, Some(&to.path))?;
                }
            }
        }
        for c in &self.report.removed {
            db.remove_states(w, c)?;
        }
        if self.fresh {
            // Its rows are there already.
        } else if self.staged() {
            self.recount
                .check("states", db.adopt_states(w, key)?, self.states.len())?;
            self.recount.check(
                "transitions",
                db.adopt_transitions(w, key)?,
                self.transitions.len(),
            )?;
        } else {
            for state in &self.states {
                db.put_state(w, state)?;
            }
            for c in &self.report.edited {
                db.mark_edit(w, c, Measure::Complexity, self.report.revision, self.at)?;
            }
            for t in &self.transitions {
                db.append(w, t)?;
            }
        }
        self.updates.apply(&db)?;
        if self.report.mode == "first" {
            let awaited = format!("awaited:{w}");
            if let Some(record) = &self.conditional {
                db.set_while_present(&format!("recount:{w}"), record, &awaited)?;
            }
            db.set_meta(&awaited, None)?;
        }
        Ok(())
    }
    /// After publication commits, remove only reserved rows, before the next round.
    pub fn cleanups(&self) -> usize {
        if self.fresh || !self.staged() {
            return 0;
        }
        Recount::chunks(
            self.staged_files()
                .len()
                .max(self.states.len())
                .max(self.transitions.len()),
        )
    }
    pub fn cleanup(&self, tx: &Transaction<'_>) -> Result<()> {
        self.recount.clear(tx)
    }
    /// Single-job alternative to `stage` + `publish`. The caller owns rollback.
    pub fn apply(&self, tx: &Transaction<'_>) -> Result<()> {
        for i in 0..self.stages() {
            self.stage(tx, i)?;
        }
        self.publish(tx)?;
        for _ in 0..self.cleanups() {
            self.cleanup(tx)?;
        }
        Ok(())
    }
    pub(super) fn commit_publication(&self, db: &Store) -> Result<()> {
        for i in 0..self.stages() {
            db.write(|tx| self.stage(tx, i))?;
        }
        db.write(|tx| self.publish(tx))
    }
    pub(super) fn cleanup_reserved(&self, db: &Store) -> Result<()> {
        for _ in 0..self.cleanups() {
            db.write(|tx| self.cleanup(tx))?;
        }
        Ok(())
    }
}
