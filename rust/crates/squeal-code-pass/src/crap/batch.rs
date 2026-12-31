//! The standalone pass has a durable policy-switch boundary, even if the
//! subsequent judgment fails. Daemon jobs can use the same writes separately
//! or inside one caller-owned transaction.
use super::{Step, StepReport, Work, judge::Changes, snapshot::begun};
use crate::store::{CodeCheck, CodeState, Measure, Metadata, Recount, Store, StoreTx, Transition};
use rusqlite::{Result, Transaction};

const CHUNK: usize = 256;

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
    recount: Recount,
    /// The first judgement of the worktree. Every reader leaves its rows out
    /// until there is a summary, so its parts need no other name (032-1319).
    pub(super) first: bool,
    states: Vec<CodeState>,
    edits: Vec<(CodeCheck, Measure, i64)>,
    transitions: Vec<Transition>,
    pub(super) updates: Metadata,
    pub(super) report: StepReport,
    pub(super) work: Work,
}
impl Batch {
    pub(super) fn new(step: &Step, recount: Recount) -> Self {
        Self {
            worktree: step.worktree.into(),
            at: step.at,
            switch: None,
            seeds: Vec::new(),
            recount,
            first: false,
            states: Vec::new(),
            edits: Vec::new(),
            transitions: Vec::new(),
            updates: Metadata::default(),
            report: StepReport::default(),
            work: Work::default(),
        }
    }
    pub fn report(&self) -> &StepReport {
        &self.report
    }
    pub fn work(&self) -> Work {
        self.work
    }
    pub(super) fn stage_seeds(&mut self, seeds: &mut Vec<CodeState>) {
        if !seeds.is_empty() {
            self.seeds.push(std::mem::take(seeds));
        }
    }
    pub(super) fn add(&mut self, path: &str, changes: Changes) {
        self.states.extend(changes.states);
        self.edits.extend(changes.edits);
        self.transitions.extend(changes.transitions);
        if let Some(text) = changes.evidence {
            self.updates.set(
                format!("coverage:{}:{path}", self.worktree),
                (!text.is_empty()).then_some(text),
            );
        }
    }
    fn setup(&self) -> usize {
        usize::from(self.switch.is_some()) + self.seeds.len()
    }
    fn staged(&self) -> bool {
        self.states.len() > CHUNK
    }
    /// Under the reserved name, which nobody reads.
    fn reserved(&self) -> bool {
        self.staged() && !self.first
    }
    /// Policy switch and quiet seeds first. Then the judgment in chunks, which
    /// nobody sees until the atomic publish.
    pub fn stages(&self) -> usize {
        if !self.staged() {
            return self.setup();
        }
        self.setup()
            + self.recount.reset
            + self.states.len().div_ceil(CHUNK)
            + self.edits.len().div_ceil(CHUNK)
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
        let mut i = index - usize::from(self.switch.is_some());
        if let Some(seeds) = self.seeds.get(i) {
            return put(&db, &self.worktree, seeds);
        }
        if index >= self.stages() {
            return Err(rusqlite::Error::InvalidParameterName(format!(
                "stage {index}"
            )));
        }
        i -= self.seeds.len();
        if i < self.recount.reset {
            return self.recount.clear(tx);
        }
        i -= self.recount.reset;
        let key = match self.reserved() {
            true => &self.recount.key,
            false => &self.worktree,
        };
        if let Some(states) = self.states.chunks(CHUNK).nth(i) {
            if self.first && i == 0 {
                db.set_meta(&begun(key), Some("1"))?;
            }
            return put(&db, key, states);
        }
        i -= self.states.len().div_ceil(CHUNK);
        mark(&db, key, self.edits.chunks(CHUNK).nth(i).unwrap(), self.at)
    }
    /// Nothing to publish: what is stored says the same.
    pub fn is_empty(&self) -> bool {
        self.states.is_empty()
            && self.edits.is_empty()
            && self.transitions.is_empty()
            && self.updates.is_empty()
    }
    /// After every stage commits, publish states, transitions, evidence and cursor.
    pub fn publish(&self, tx: &Transaction<'_>) -> Result<()> {
        self.judgment(tx, self.staged())
    }
    fn judgment(&self, tx: &Transaction<'_>, staged: bool) -> Result<()> {
        let db = StoreTx::new(tx);
        let w = &self.worktree;
        if self.first {
            db.set_meta(&begun(w), None)?;
        }
        if staged && self.reserved() {
            self.recount.check(
                "states",
                db.adopt_states(w, &self.recount.key)?,
                self.states.len(),
            )?;
        } else if !staged {
            put(&db, w, &self.states)?;
            mark(&db, w, &self.edits, self.at)?;
        }
        for t in &self.transitions {
            db.append(w, t)?;
        }
        self.updates.apply(&db)
    }
    /// Run after publish and before another pass or coverage step for this worktree.
    pub fn cleanups(&self) -> usize {
        if self.reserved() {
            Recount::chunks(self.states.len())
        } else {
            0
        }
    }
    pub fn cleanup(&self, tx: &Transaction<'_>) -> Result<()> {
        self.recount.clear(tx)
    }
    /// Standalone callers keep the judgment in one transaction without staging
    /// any new rows that might survive a rejected judgment.
    pub fn apply(&self, tx: &Transaction<'_>) -> Result<()> {
        for i in 0..self.setup() {
            self.stage(tx, i)?;
        }
        self.judgment(tx, false)
    }
    pub(super) fn commit(self, db: &Store) -> Result<StepReport> {
        for i in 0..self.setup() {
            db.write(|tx| self.stage(tx, i))?;
        }
        if !self.states.is_empty() || !self.updates.is_empty() {
            db.write(|tx| self.judgment(tx, false))?;
        }
        Ok(self.report)
    }
}
fn put(db: &StoreTx, w: &str, states: &[CodeState]) -> Result<()> {
    for state in states {
        db.put_state(w, state)?;
    }
    Ok(())
}
fn mark(db: &StoreTx, w: &str, edits: &[(CodeCheck, Measure, i64)], at: i64) -> Result<()> {
    for (id, m, rev) in edits {
        db.mark_edit(w, id, *m, *rev, at)?;
    }
    Ok(())
}
