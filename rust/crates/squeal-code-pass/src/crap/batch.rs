//! The standalone pass has a durable policy-switch boundary, even if the
//! subsequent judgment fails. Daemon jobs can use the same writes separately
//! or inside one caller-owned transaction.
use super::{Step, StepReport, judge::Changes};
use crate::store::{CodeState, Measure, Metadata, Store, StoreTx};
use rusqlite::{Result, Transaction};

#[derive(Default)]
pub(super) struct Switch {
    pub removals: Vec<(Measure, Option<String>)>,
    pub updates: Metadata,
}
/// Owned, replayable writes. Nothing borrows the step, loader keys or a connection.
pub struct Batch {
    worktree: String,
    at: i64,
    pub(super) switch: Option<Switch>,
    pub(super) seeds: Vec<Vec<CodeState>>,
    pub(super) changes: Vec<(String, Changes)>,
    pub(super) updates: Metadata,
    pub(super) report: StepReport,
}
impl Batch {
    pub(super) fn new(step: &Step) -> Self {
        Self {
            worktree: step.worktree.into(),
            at: step.at,
            switch: None,
            seeds: Vec::new(),
            changes: Vec::new(),
            updates: Metadata::default(),
            report: StepReport::default(),
        }
    }
    pub fn report(&self) -> &StepReport {
        &self.report
    }
    pub(super) fn stage_seeds(&mut self, seeds: &mut Vec<CodeState>) {
        if !seeds.is_empty() {
            self.seeds.push(std::mem::take(seeds));
        }
    }
    /// Number of jobs before the final judgment. The first is a policy switch
    /// when needed. Subsequent jobs quietly seed up to 32 files each.
    pub fn stages(&self) -> usize {
        usize::from(self.switch.is_some()) + self.seeds.len()
    }
    /// Submit in order. A committed switch must survive a later failed judgment.
    pub fn stage(&self, tx: &Transaction<'_>, index: usize) -> Result<()> {
        let db = StoreTx::new(tx);
        if index == 0
            && let Some(switch) = &self.switch
        {
            for (m, path) in &switch.removals {
                db.remove_measure(&self.worktree, *m, path.as_deref())?;
            }
            return switch.updates.apply(&db);
        }
        let i = index - usize::from(self.switch.is_some());
        let seeds = self
            .seeds
            .get(i)
            .ok_or_else(|| rusqlite::Error::InvalidParameterName(format!("stage {index}")))?;
        for state in seeds {
            db.put_state(&self.worktree, state)?;
        }
        Ok(())
    }
    /// After every stage commits, publish states, transitions, evidence and cursor.
    pub fn publish(&self, tx: &Transaction<'_>) -> Result<()> {
        let db = StoreTx::new(tx);
        for (path, changes) in &self.changes {
            changes.apply(&db, &self.worktree, self.at, path)?;
        }
        self.updates.apply(&db)
    }
    /// Single-job alternative for one outer commit or rollback, including stages.
    pub fn apply(&self, tx: &Transaction<'_>) -> Result<()> {
        for i in 0..self.stages() {
            self.stage(tx, i)?;
        }
        self.publish(tx)
    }
    pub(super) fn commit(self, db: &Store) -> Result<StepReport> {
        for i in 0..self.stages() {
            db.write(|tx| self.stage(tx, i))?;
        }
        if !self.changes.is_empty() || !self.updates.is_empty() {
            db.write(|tx| self.publish(tx))?;
        }
        Ok(self.report)
    }
}
