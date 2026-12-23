//! What a publication shares with other worktrees, in short transactions.
//! A large repository has 80 MB of lists: one transaction held the main lock
//! for 20 s, and every hook of the clone missed its time (032-546).
use super::{File, Inventory, lists::Lists, walks};
use crate::writer::{Effect, Job, Priority};
use rusqlite::{Result, Transaction, params};
use squeal_json::{Value, to_string};
use squeal_store::repos::TestFileRef;
use std::{
    collections::{BTreeSet, HashSet},
    sync::Arc,
    time::{Duration, Instant},
};

/// A part ends at the first file after this time.
pub(crate) const PART: Duration = Duration::from_millis(100);
/// A cold delete reads several pages.
const DELETES: usize = 64;

/// For a publication that is one transaction.
pub(super) fn far() -> Instant {
    Instant::now() + Duration::from_secs(3600)
}

impl Inventory {
    pub(super) fn sorted(&self) -> Vec<(&TestFileRef, &File)> {
        // Publish in primary-key order, including for the shared walk tables.
        let mut files: Vec<_> = self.files.iter().collect();
        files.sort_unstable_by_key(|(f, _)| (&f.project, &f.path));
        files
    }

    /// Store lists and walks from file `from` on, ahead of `replace_tracked`.
    /// It returns the file to go on from. No key names these rows yet. Nobody
    /// is the producer of the lists, so no reader trusts them, and a peer can
    /// still prune the walks. `replace_tracked` checks each row again.
    pub(crate) fn prepare(
        &self,
        tx: &Transaction<'_>,
        from: usize,
        end: Instant,
    ) -> Result<Option<usize>> {
        if self.tentative {
            return Ok(None);
        }
        // The same length: a page that only holds paths stays as it is later.
        let nobody = "-".repeat(self.worktree.len());
        let mut lists = Lists::new(tx, self.at, &nobody, false)?;
        let mut walks = walks::Writer::new(tx)?;
        for (i, (file, row)) in self.sorted().into_iter().enumerate().skip(from) {
            if i > from && Instant::now() >= end {
                return Ok(Some(i));
            }
            lists.publish(file, row)?;
            if let (Some(key), Some(walk)) = (&row.key, &row.walk) {
                walks.store(self, file, key, walk)?;
            }
        }
        Ok(None)
    }

    pub(super) fn sweep_all(&self, tx: &Transaction<'_>) -> Result<()> {
        self.sweep().map_or(Ok(None), |s| s.until(tx, far()))?;
        Ok(())
    }

    pub(crate) fn sweep(&self) -> Option<Sweep> {
        let keyed = self.files.iter().filter(|(_, row)| row.key.is_some());
        (!self.tentative).then(|| Sweep {
            files: Arc::new(keyed.map(|(file, _)| file.clone()).collect()),
            projects: self.projects.keys().cloned().collect(),
            after: Default::default(),
            environments: BTreeSet::new(),
        })
    }
}

/// Drop the walks that no worktree's key names any more, then the project
/// walks that nothing names. Run it after the keys are published.
#[derive(Clone)]
pub(crate) struct Sweep {
    files: Arc<HashSet<TestFileRef>>,
    projects: Vec<String>,
    /// The last path and key seen of the last project.
    after: (String, String),
    environments: BTreeSet<String>,
}

impl Sweep {
    pub(crate) fn job(self, worktree: &str) -> Job<Option<Self>> {
        Job::journal(worktree, Priority::Prune, move |tx, _| {
            // No walk is an input of a classification.
            let effect = Effect::Files {
                dirty: vec![],
                inventory: None,
            };
            Ok((self.part(tx, Instant::now() + PART)?, effect))
        })
    }

    /// What is left of it after `end`.
    pub(crate) fn until(self, tx: &Transaction<'_>, end: Instant) -> Result<Option<Self>> {
        let mut left = Some(self);
        while let Some(sweep) = &left
            && Instant::now() < end
        {
            left = sweep.part(tx, end)?;
        }
        Ok(left)
    }

    pub(super) fn part(&self, tx: &Transaction<'_>, end: Instant) -> Result<Option<Self>> {
        let mut next = self.clone();
        let Some(project) = self.projects.last() else {
            return Ok(None);
        };
        let mut stale = vec![];
        let mut done = true;
        {
            let mut query = tx.prepare(
                "SELECT path,key,environment,EXISTS(SELECT 1 FROM test_file_keys k
                    WHERE k.key=i.key AND k.project=i.project AND k.path=i.path)
                 FROM test_file_imports i WHERE project=?1 AND (path,key)>(?2,?3)
                 ORDER BY path,key",
            )?;
            let mut rows = query.query(params![project, self.after.0, self.after.1])?;
            while let Some(row) = rows.next()? {
                next.after = (row.get(0)?, row.get(1)?);
                // Delisting must leave the last walk alone. A peer can still own an old key.
                if !row.get::<_, bool>(3)?
                    && (self.files).contains(&TestFileRef::new(project, &next.after.0))
                {
                    stale.push(next.after.clone());
                } else {
                    next.environments.insert(row.get(2)?);
                }
                if stale.len() == DELETES || Instant::now() >= end {
                    done = false;
                    break;
                }
            }
        }
        let mut delete =
            tx.prepare("DELETE FROM test_file_imports WHERE project=? AND path=? AND key=?")?;
        for (path, key) in &stale {
            delete.execute([project, path, key])?;
        }
        if done {
            // A publication under way writes its project walks again at its end.
            tx.execute(
                "DELETE FROM environment_walks WHERE project=?1
                 AND environment NOT IN (SELECT hash FROM worktree_environment_hashes WHERE project=?1)
                 AND environment NOT IN (SELECT value FROM json_each(?2))",
                params![
                    project,
                    to_string(&Value::from(next.environments.into_iter().collect::<Vec<_>>()))
                ],
            )?;
            next.projects.pop();
            next.after = Default::default();
            next.environments = BTreeSet::new();
        }
        Ok(Some(next))
    }
}
