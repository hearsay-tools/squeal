//! Capture the pending engine view before entering the main-store writer.
mod capture;
mod sets;
mod shared;
mod walks;
pub(crate) mod withheld;
pub(crate) mod witness;
pub(crate) use shared::Grown;
pub use shared::{Delta, Growth, Shared, load, stamp};

use rusqlite::{Result, Transaction, params};
use squeal_json::{Value, to_string};
use squeal_store::repos::TestFileRef;
use std::collections::HashMap;

/// One retryable full publication. Membership is local, closures and walks are not.
pub struct Inventory {
    tentative: bool,
    worktree: String,
    revision: i64,
    at: i64,
    projects: HashMap<String, Project>,
    files: HashMap<TestFileRef, File>,
    failed: withheld::Failed,
}

struct Project {
    hash: String,
    descriptor: String,
    files: String,
    roots: String,
    imports: Vec<u8>,
}

struct File {
    pending: Option<&'static str>,
    key: Option<String>,
    paths: String,
    walk: Option<Walk>,
    has_view: bool,
}

struct Walk {
    hash: String,
    bytes: Vec<u8>,
}

impl Inventory {
    /// Apply inside the caller's main transaction. Reclassify known states against these
    /// key rows and process the returned removals before committing. Never ack on error.
    pub fn replace(&self, tx: &Transaction<'_>) -> Result<Vec<TestFileRef>> {
        self.replace_tracked(tx).map(|(removed, _)| removed)
    }

    pub(crate) fn replace_tracked(
        &self,
        tx: &Transaction<'_>,
    ) -> Result<(Vec<TestFileRef>, Vec<TestFileRef>)> {
        self.environments(tx)?;
        // Publish in primary-key order, including for the shared walk tables.
        let mut files: Vec<_> = self.files.iter().collect();
        files.sort_unstable_by_key(|(f, _)| (&f.project, &f.path));
        let mut dirty = Vec::new();
        let removed = self.membership(tx, &files, &mut dirty)?;
        dirty.extend(self.failed.apply(tx, &self.worktree, self.revision)?);
        if !self.tentative {
            self.closures(tx, &files)?;
        }
        Ok((removed, dirty))
    }

    fn environments(&self, tx: &Transaction<'_>) -> Result<()> {
        let mut environment = tx.prepare(
            "INSERT INTO environments(hash,descriptor,recorded_at) VALUES (?,?,?)
             ON CONFLICT(hash) DO UPDATE SET descriptor=excluded.descriptor,
                 recorded_at=excluded.recorded_at
             WHERE json_type(environments.descriptor,'$.browser') IS NULL
               AND json_type(excluded.descriptor,'$.browser') IS NOT NULL",
        )?;
        let mut associate = tx.prepare(
            "INSERT INTO worktree_environment_hashes(worktree_id,project,hash,recorded_at)
             VALUES (?,?,?,?) ON CONFLICT(worktree_id,project) DO UPDATE SET
                 hash=excluded.hash,recorded_at=excluded.recorded_at
             WHERE hash<>excluded.hash",
        )?;
        let mut walk = tx.prepare(
            "INSERT INTO environment_walks(project,environment,files,roots,imports,recorded_at)
             VALUES (?,?,?,?,?,?) ON CONFLICT(project,environment) DO NOTHING",
        )?;
        for (name, p) in &self.projects {
            environment.execute(params![p.hash, p.descriptor, self.at])?;
            associate.execute(params![self.worktree, name, p.hash, self.at])?;
            if !self.tentative {
                walk.execute(params![name, p.hash, p.files, p.roots, p.imports, self.at])?;
            }
        }
        let names: Vec<_> = self.projects.keys().collect();
        tx.execute(
            "DELETE FROM worktree_environment_hashes WHERE worktree_id=?
            AND project NOT IN (SELECT value FROM json_each(?))",
            params![self.worktree, to_string(&Value::from(names))],
        )?;
        Ok(())
    }

    fn membership(
        &self,
        tx: &Transaction<'_>,
        files: &[(&TestFileRef, &File)],
        dirty: &mut Vec<TestFileRef>,
    ) -> Result<Vec<TestFileRef>> {
        let mut current = tx.prepare(
            "SELECT project,path,key,revision,pending FROM test_file_keys
             WHERE worktree_id=? ORDER BY project,path",
        )?;
        let mut rows = current.query([&self.worktree])?;
        let mut removed = Vec::new();
        let mut changed = Vec::new();
        let mut next = files.iter().copied().peekable();
        while let Some(row) = rows.next()? {
            let project = row.get_ref(0)?.as_str()?;
            let path = row.get_ref(1)?.as_str()?;
            let id = (project, path);
            while let Some(pair) = next.next_if(|(f, _)| (f.project.as_str(), f.path.as_str()) < id)
            {
                dirty.push(pair.0.clone());
                changed.push(pair);
            }
            let Some((file, entry)) =
                next.next_if(|(f, _)| (f.project.as_str(), f.path.as_str()) == id)
            else {
                // `failed.apply` handles the files of a failed runner.
                if !self.failed.covers(project) {
                    removed.push(TestFileRef::new(project, path));
                }
                continue;
            };
            if row.get_ref(4)?.as_str_or_null()? != entry.pending
                || row.get_ref(2)?.as_str_or_null()? != entry.key.as_deref()
            {
                dirty.push(file.clone());
                changed.push((file, entry));
            } else {
                if entry.key.is_none() {
                    dirty.push(file.clone());
                }
                if row.get::<_, i64>(3)? != self.revision {
                    changed.push((file, entry));
                }
            }
        }
        let mut delete =
            tx.prepare("DELETE FROM test_file_keys WHERE worktree_id=? AND project=? AND path=?")?;
        for file in &removed {
            delete.execute([&self.worktree, &file.project, &file.path])?;
        }
        let mut upsert = tx.prepare(
            "INSERT INTO test_file_keys(worktree_id,project,path,key,revision,pending)
            VALUES (?,?,?,?,?,?) ON CONFLICT(worktree_id,project,path) DO UPDATE SET
            key=excluded.key,revision=excluded.revision,pending=excluded.pending",
        )?;
        changed.extend(next.inspect(|(file, _)| dirty.push((*file).clone())));
        for (file, row) in changed {
            upsert.execute(params![
                self.worktree,
                file.project,
                file.path,
                row.key,
                self.revision,
                row.pending
            ])?;
        }
        Ok(removed)
    }

    fn closures(&self, tx: &Transaction<'_>, files: &[(&TestFileRef, &File)]) -> Result<()> {
        // A post-walk view alone cannot prove the before/after equality for an own walk.
        tx.execute(
            "DELETE FROM test_file_own_walks WHERE worktree_id=?",
            [&self.worktree],
        )?;
        // A new timestamp or producer is observable even when the paths match.
        let mut list = tx.prepare(
            "INSERT INTO test_files(project,path,closure_paths,complete,method,updated_at,updated_by)
             VALUES (?,?,?,0,'static imports plus declared inputs',?,?)
             ON CONFLICT(project,path) DO UPDATE SET closure_paths=excluded.closure_paths,
                complete=0,method=excluded.method,updated_at=excluded.updated_at,updated_by=excluded.updated_by
             WHERE updated_at<>excluded.updated_at OR updated_by<>excluded.updated_by
                OR complete<>0 OR method<>excluded.method OR closure_paths<>excluded.closure_paths",
        )?;
        // No package proof is captured. Only invalidate actual rows, not every
        // fresh file, and never rely on local membership to infer shared absence.
        let has_packages = tx
            .prepare("SELECT 1 FROM test_file_list_package_views")?
            .exists([])?;
        let mut packages =
            tx.prepare("SELECT 1 FROM test_file_list_package_views WHERE project=? AND path=?")?;
        let mut drop_packages =
            tx.prepare("DELETE FROM test_file_list_package_views WHERE project=? AND path=?")?;
        let mut walks = walks::Writer::new(tx)?;
        for &(file, row) in files {
            list.execute(params![
                file.project,
                file.path,
                row.paths,
                self.at,
                self.worktree
            ])?;
            let id = [&file.project, &file.path];
            if has_packages && packages.exists(id)? {
                drop_packages.execute(id)?;
            }
            walks.publish(self, file, row)?;
        }
        let mut prune = tx.prepare(
            "DELETE FROM environment_walks WHERE project=?1
             AND environment NOT IN (SELECT hash FROM worktree_environment_hashes WHERE project=?1)
             AND environment NOT IN (SELECT environment FROM test_file_imports WHERE project=?1)",
        )?;
        for project in self.projects.keys() {
            prune.execute([project])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
