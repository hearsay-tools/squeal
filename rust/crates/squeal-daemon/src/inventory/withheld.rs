//! The files of a runner that cannot start or list (003-52). They stay listed
//! without a key, so they read `unknown`, and one meta row says why.
use rusqlite::{Result, Transaction, params};
use squeal_engine::assembly::{NoRunner, Withheld, WorktreeEngine};
use squeal_store::{
    failed_runners::{FailedRunner, FailedRunners, key},
    repos::TestFileRef,
};
use std::collections::BTreeSet;

#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct Failed {
    runners: Vec<FailedRunner>,
    held: Withheld,
}

impl Failed {
    pub fn of(engine: &WorktreeEngine) -> Self {
        Self {
            runners: engine.failed_runners(),
            held: engine.withheld(),
        }
    }
    #[cfg(test)]
    pub(super) fn all() -> Self {
        Self {
            runners: vec![FailedRunner::every("unavailable".into())],
            held: Withheld::all(),
        }
    }
    /// No runner can be configured: no file has one. Any other error says
    /// nothing about the files, which keep their keys.
    pub fn ended(e: &std::io::Error) -> Self {
        if let Some(runner) = NoRunner::of(e) {
            return Self {
                runners: vec![runner],
                held: Withheld::all(),
            };
        }
        let reason = format!("Squeal's engine stopped with an error: {e}");
        Self {
            runners: vec![FailedRunner::every(reason)],
            held: Withheld::default(),
        }
    }
    /// For the transaction of the pending inventory.
    pub fn pending(engine: &WorktreeEngine) -> Self {
        let (runners, held) = engine.pending_failures();
        Self { runners, held }
    }
    pub fn is_empty(&self) -> bool {
        self.runners.is_empty()
    }
    pub fn covers(&self, project: &str) -> bool {
        self.held.covers(project)
    }

    /// Returns the files that lost a key or a claim, for the caller to
    /// reclassify in the same transaction.
    pub fn apply(
        &self,
        tx: &Transaction<'_>,
        worktree: &str,
        revision: i64,
    ) -> Result<Vec<TestFileRef>> {
        let mut mirror = super::Mirror::take(tx)?;
        let withdrawn = self.apply_into(tx, worktree, revision, &mut mirror)?;
        mirror.keep(tx)?;
        Ok(withdrawn)
    }

    pub(super) fn apply_into(
        &self,
        tx: &Transaction<'_>,
        worktree: &str,
        revision: i64,
        mirror: &mut super::Mirror,
    ) -> Result<Vec<TestFileRef>> {
        let meta = key(worktree);
        if self.is_empty() {
            tx.execute("DELETE FROM meta WHERE key=?", [meta])?;
            return Ok(vec![]);
        }
        let mut stored = tx.prepare(
            "SELECT project,path,key IS NOT NULL OR pending IS NOT NULL
             FROM test_file_keys WHERE worktree_id=? ORDER BY project,path",
        )?;
        let mut rows = stored.query([worktree])?;
        let mut projects = BTreeSet::new();
        let mut files = 0;
        let mut withdrawn = vec![];
        while let Some(row) = rows.next()? {
            let project: String = row.get(0)?;
            if !self.covers(&project) {
                continue;
            }
            files += 1;
            if row.get(2)? {
                withdrawn.push(TestFileRef::new(project.clone(), row.get::<_, String>(1)?));
            }
            projects.insert(project);
        }
        let mut withdraw = tx.prepare(
            "UPDATE main.test_file_keys SET key=NULL,pending=NULL,revision=?3
             WHERE worktree_id=?1 AND project=?2
             AND (key IS NOT NULL OR pending IS NOT NULL OR revision<>?3)",
        )?;
        let mut handover = super::Handover::default();
        for project in &projects {
            handover.project(tx, worktree, project)?;
            withdraw.execute(params![worktree, project, revision])?;
        }
        handover.finish_into(tx, mirror)?;
        let row = FailedRunners {
            runners: self.runners.clone(),
            projects: projects.into_iter().collect(),
            files,
        };
        tx.execute(
            "INSERT INTO meta(key,value) VALUES (?,?) ON CONFLICT(key)
             DO UPDATE SET value=excluded.value WHERE value<>excluded.value",
            [meta, row.encode()],
        )?;
        Ok(withdrawn)
    }
}
