//! Drop the walks that no worktree's key names any more, then the project
//! walks that nothing names. Run it after the keys are published.
//!
//! The files whose keys moved are enough while the mirror knows of every move
//! (032-554). A whole pass reads every walk of a project: without a mirror,
//! after an environment moved, and else once in `mirror::WHOLE`.
use super::{
    Inventory,
    mirror::Mirror,
    parts::{PART, far},
};
use crate::writer::{Effect, Job, Priority};
use rusqlite::{Result, Transaction, params};
use squeal_json::{Value, to_string};
use squeal_store::repos::TestFileRef;
use std::{
    collections::{BTreeSet, HashSet},
    sync::Arc,
    time::Instant,
};

/// A cold delete reads several pages.
const DELETES: usize = 64;

#[cfg(test)]
thread_local! {
    /// Stored walks that a whole pass read, and files looked at alone.
    pub(super) static LOOKED: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

impl Inventory {
    pub(super) fn sweep_all(&self, tx: &Transaction<'_>) -> Result<()> {
        self.sweep(tx)?.map_or(Ok(None), |s| s.until(tx, far()))?;
        Ok(())
    }

    /// Only for the files that this worktree keys: delisting must leave the
    /// last walk alone.
    pub(crate) fn sweep(&self, tx: &Transaction<'_>) -> Result<Option<Sweep>> {
        if self.tentative || self.partial {
            return Ok(None);
        }
        let mirror = Mirror::take(tx)?;
        let projects: Vec<_> = (self.projects.keys())
            .filter(|p| mirror.needs_sweep(p))
            .cloned()
            .collect();
        let keyed = |file: &&TestFileRef| self.files.get(file).is_some_and(|r| r.key.is_some());
        let whole = |file: &&TestFileRef| projects.contains(&file.project);
        let loose: Vec<_> = (mirror.loose.iter())
            .filter(|f| keyed(f) && !whole(f))
            .cloned()
            .collect();
        let files = (self.files.keys())
            .filter(|f| keyed(f) && whole(f))
            .cloned()
            .collect();
        mirror.keep(tx)?;
        if projects.is_empty() && loose.is_empty() {
            return Ok(None);
        }
        Ok(Some(Sweep {
            loose,
            files: Arc::new(files),
            projects,
            after: Default::default(),
            environments: BTreeSet::new(),
        }))
    }
}

#[derive(Clone)]
pub(crate) struct Sweep {
    /// Files to look at alone.
    loose: Vec<TestFileRef>,
    /// The keyed files of `projects`, whose walks are all looked at.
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
        let mut mirror = Mirror::take(tx)?;
        if !next.loose.is_empty() {
            next.moved(tx, &mut mirror, end)?;
        } else if let Some(project) = self.projects.last() {
            next.whole(tx, &mut mirror, project, end)?;
        }
        mirror.keep(tx)?;
        let done = next.loose.is_empty() && next.projects.is_empty();
        Ok((!done).then_some(next))
    }

    fn moved(&mut self, tx: &Transaction<'_>, mirror: &mut Mirror, end: Instant) -> Result<()> {
        let mut walks = tx.prepare(
            "SELECT key,EXISTS(SELECT 1 FROM worktree_environment_hashes h
                WHERE h.project=i.project AND h.hash=i.environment)
             FROM test_file_imports i WHERE project=?1 AND path=?2 AND NOT EXISTS(
                SELECT 1 FROM test_file_keys k
                WHERE k.key=i.key AND k.project=i.project AND k.path=i.path)",
        )?;
        let mut delete = delete(tx)?;
        let mut deleted = 0;
        while deleted < DELETES
            && let Some(file) = self.loose.pop()
        {
            #[cfg(test)]
            LOOKED.set((LOOKED.get().0, LOOKED.get().1 + 1));
            let stale = walks
                .query_map([&file.project, &file.path], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<Vec<(String, bool)>>>()?;
            for (key, used) in stale {
                delete.execute([&file.project, &file.path, &key])?;
                mirror.pruned(&file, &key);
                deleted += 1;
                if !used {
                    // It can be the last one of its environment.
                    mirror.sweep_whole();
                }
            }
            mirror.loose.remove(&file);
            if Instant::now() >= end {
                break;
            }
        }
        Ok(())
    }

    fn whole(
        &mut self,
        tx: &Transaction<'_>,
        mirror: &mut Mirror,
        project: &str,
        end: Instant,
    ) -> Result<()> {
        let start = self.after.0.clone();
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
                #[cfg(test)]
                LOOKED.set((LOOKED.get().0 + 1, LOOKED.get().1));
                self.after = (row.get(0)?, row.get(1)?);
                let file = TestFileRef::new(project, &self.after.0);
                let ours = self.files.contains(&file);
                // Of the first file, an earlier part saw some keys.
                if ours && self.after.0 != start {
                    mirror.loose.remove(&file);
                }
                // A peer can still own an old key.
                let named = row.get::<_, bool>(3)?;
                if ours && !named {
                    stale.push((file, self.after.1.clone()));
                } else {
                    self.environments.insert(row.get(2)?);
                    if !named {
                        // Left for a worktree that keys the file.
                        mirror.loose.insert(file);
                    }
                }
                if stale.len() == DELETES || Instant::now() >= end {
                    done = false;
                    break;
                }
            }
        }
        let mut delete = delete(tx)?;
        for (file, key) in &stale {
            delete.execute([project, &file.path, key])?;
            mirror.pruned(file, key);
        }
        if done {
            // A publication under way writes its project walks again at its end.
            let kept = std::mem::take(&mut self.environments);
            let kept = Value::from(kept.into_iter().collect::<Vec<_>>());
            tx.execute(
                "DELETE FROM environment_walks WHERE project=?1
                 AND environment NOT IN (SELECT hash FROM worktree_environment_hashes WHERE project=?1)
                 AND environment NOT IN (SELECT value FROM json_each(?2))",
                params![project, to_string(&kept)],
            )?;
            mirror.swept(project);
            self.projects.pop();
            self.after = Default::default();
        }
        Ok(())
    }
}

fn delete<'a>(tx: &'a Transaction<'_>) -> Result<rusqlite::Statement<'a>> {
    tx.prepare("DELETE FROM test_file_imports WHERE project=? AND path=? AND key=?")
}
