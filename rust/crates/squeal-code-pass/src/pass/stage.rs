//! Counts and reserved recount rows may be staged in bounded writer jobs. Only
//! publication changes the worktree's file index, states, history and cursor.
use super::{Id, Pass, Report, Round, judge::Judged, matcher, meta::Meta};
use crate::store::{CodeFile, CodeState, CountRow, Measure, Metadata, Store, StoreTx, Transition};
use rusqlite::{Result, Transaction};
use std::collections::HashSet;

/// Immutable and replayable after a proven rollback. For large rounds submit
/// stage indices in order, then publish. Never acknowledge a failed ticket.
pub struct Batch {
    worktree: String,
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
            at: r.at,
            limit: p.part_files.max(1),
            files: Vec::new(),
            retry: HashSet::new(),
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
    /// Number of bounded jobs before the final swap. Serialize these for a worktree.
    pub fn stages(&self) -> usize {
        let counts = self.counts.len().div_ceil(COUNT_LIMIT);
        if !self.staged() {
            return counts;
        }
        counts
            + 1
            + self.states.len().div_ceil(self.limit)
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
        let key = format!("{} recount", self.worktree);
        let mut i = index - self.counts.len().div_ceil(COUNT_LIMIT);
        if i == 0 {
            return db.clear_stage(&key);
        }
        i -= 1;
        if let Some(states) = self.states.chunks(self.limit).nth(i) {
            for state in states {
                db.put_state(&key, state)?;
            }
            return Ok(());
        }
        i -= self.states.len().div_ceil(self.limit);
        if let Some(edits) = self.report.edited.chunks(self.limit).nth(i) {
            for c in edits {
                db.mark_edit(&key, c, Measure::Complexity, self.report.revision, self.at)?;
            }
            return Ok(());
        }
        i -= self.report.edited.len().div_ceil(self.limit);
        for t in self.transitions.chunks(self.limit).nth(i).unwrap() {
            db.append(&key, t)?;
        }
        Ok(())
    }
    /// After every stage commits, publish the entire revision in one writer job.
    pub fn publish(&self, tx: &Transaction<'_>) -> Result<()> {
        let db = StoreTx::new(tx);
        let w = &self.worktree;
        let key = format!("{w} recount");
        for f in &self.files {
            db.put_file(w, f)?;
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
        if !self.staged() || db.adopt_states(w, &key)? != self.states.len() {
            for state in &self.states {
                db.put_state(w, state)?;
            }
            for c in &self.report.edited {
                db.mark_edit(w, c, Measure::Complexity, self.report.revision, self.at)?;
            }
        }
        if !self.staged()
            || db.adopt_transitions(w, &key, self.transitions.len())? != self.transitions.len()
        {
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
        if self.staged() {
            db.clear_stage(&key)?;
        }
        Ok(())
    }
    /// Single-job alternative to `stage` + `publish`. The caller owns rollback.
    pub fn apply(&self, tx: &Transaction<'_>) -> Result<()> {
        for i in 0..self.stages() {
            self.stage(tx, i)?;
        }
        self.publish(tx)
    }
    pub(super) fn commit(&self, db: &Store) -> Result<()> {
        for i in 0..self.stages() {
            db.write(|tx| self.stage(tx, i))?;
        }
        db.write(|tx| self.publish(tx))
    }
}
