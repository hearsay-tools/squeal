//! Capture the pending engine view before entering the main-store writer.
mod capture;
mod sets;
mod shared;
pub use shared::{Delta, Growth, Shared, load, stamp};

use rusqlite::{Result, Transaction, params};
use squeal_json::{Value, to_string};
use squeal_keys::digest::sha256;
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
}

struct Project {
    hash: String,
    descriptor: String,
    files: String,
    roots: String,
    imports: Vec<u8>,
}

struct File {
    key: Option<String>,
    paths: String,
    walk: Option<Walk>,
    has_view: bool,
}

struct Walk {
    hash: String,
    bytes_hash: [u8; 32],
    bytes: Vec<u8>,
}

impl Inventory {
    /// Apply inside the caller's main transaction. Reclassify known states against these
    /// key rows and process the returned removals before committing. Never ack on error.
    pub fn replace(&self, tx: &Transaction<'_>) -> Result<Vec<TestFileRef>> {
        self.environments(tx)?;
        let removed = self.membership(tx)?;
        if !self.tentative {
            self.closures(tx)?;
        }
        Ok(removed)
    }

    fn environments(&self, tx: &Transaction<'_>) -> Result<()> {
        for (name, p) in &self.projects {
            tx.execute(
                "INSERT INTO environments(hash,descriptor,recorded_at) VALUES (?,?,?)
                 ON CONFLICT(hash) DO UPDATE SET descriptor=excluded.descriptor,
                     recorded_at=excluded.recorded_at
                 WHERE json_type(environments.descriptor,'$.browser') IS NULL
                   AND json_type(excluded.descriptor,'$.browser') IS NOT NULL",
                params![p.hash, p.descriptor, self.at],
            )?;
            tx.execute(
                "INSERT INTO worktree_environment_hashes(worktree_id,project,hash,recorded_at)
                 VALUES (?,?,?,?) ON CONFLICT(worktree_id,project) DO UPDATE SET
                     hash=excluded.hash,recorded_at=excluded.recorded_at
                 WHERE hash<>excluded.hash",
                params![self.worktree, name, p.hash, self.at],
            )?;
            if self.tentative {
                continue;
            }
            tx.execute(
                "INSERT INTO environment_walks(project,environment,files,roots,imports,recorded_at)
                VALUES (?,?,?,?,?,?) ON CONFLICT(project,environment) DO NOTHING",
                params![name, p.hash, p.files, p.roots, p.imports, self.at],
            )?;
        }
        let names: Vec<_> = self.projects.keys().collect();
        tx.execute(
            "DELETE FROM worktree_environment_hashes WHERE worktree_id=?
            AND project NOT IN (SELECT value FROM json_each(?))",
            params![self.worktree, to_string(&Value::from(names))],
        )?;
        Ok(())
    }

    fn membership(&self, tx: &Transaction<'_>) -> Result<Vec<TestFileRef>> {
        let mut current = tx.prepare(
            "SELECT project,path FROM test_file_keys WHERE worktree_id=? ORDER BY project,path",
        )?;
        let mut removed = Vec::new();
        for row in current.query_map([&self.worktree], |r| {
            Ok(TestFileRef {
                project: r.get(0)?,
                path: r.get(1)?,
            })
        })? {
            let file = row?;
            if !self.files.contains_key(&file) {
                removed.push(file);
            }
        }
        let mut delete =
            tx.prepare("DELETE FROM test_file_keys WHERE worktree_id=? AND project=? AND path=?")?;
        for file in &removed {
            delete.execute([&self.worktree, &file.project, &file.path])?;
        }
        let mut upsert = tx.prepare(
            "INSERT INTO test_file_keys(worktree_id,project,path,key,revision,pending)
            VALUES (?,?,?,?,?,NULL) ON CONFLICT(worktree_id,project,path) DO UPDATE SET
            key=excluded.key,revision=excluded.revision,pending=NULL
            WHERE key IS NOT excluded.key OR revision<>excluded.revision OR pending IS NOT NULL",
        )?;
        for (file, row) in &self.files {
            upsert.execute(params![
                self.worktree,
                file.project,
                file.path,
                row.key,
                self.revision
            ])?;
        }
        Ok(removed)
    }

    fn closures(&self, tx: &Transaction<'_>) -> Result<()> {
        // A post-walk view alone cannot prove the before/after equality for an own walk.
        tx.execute(
            "DELETE FROM test_file_own_walks WHERE worktree_id=?",
            [&self.worktree],
        )?;
        let mut list = tx.prepare(
            "INSERT OR REPLACE INTO test_files
            (project,path,closure_paths,complete,method,updated_at,updated_by)
            VALUES (?,?,?,0,'static imports plus declared inputs',?,?)",
        )?;
        let mut drop_packages =
            tx.prepare("DELETE FROM test_file_list_package_views WHERE project=? AND path=?")?;
        let mut unbind =
            tx.prepare("DELETE FROM test_file_list_walks WHERE project=? AND path=?")?;
        let mut insert = tx.prepare(
            "INSERT INTO test_file_imports(project,path,key,environment,imports,recorded_at)
            VALUES (?,?,?,?,?,?) ON CONFLICT(project,path,key) DO NOTHING",
        )?;
        let mut stored = tx.prepare(
            "SELECT imports FROM test_file_imports
             WHERE project=? AND path=? AND key=? AND environment=?",
        )?;
        let mut bind = tx.prepare(
            "INSERT INTO test_file_list_walks
             (project,path,key,walk_hash,list_updated_at,list_updated_by,recorded_at)
             VALUES (?,?,?,?,?,?,?)",
        )?;
        // Only while writing this file's new list. Delisting must leave its last walk alone.
        let mut prune = tx.prepare(
            "DELETE FROM test_file_imports AS i WHERE project=? AND path=? AND key<>?
             AND NOT EXISTS (SELECT 1 FROM test_file_keys k
                 WHERE k.key=i.key AND k.project=i.project AND k.path=i.path)",
        )?;
        for (file, row) in &self.files {
            let id = [&file.project, &file.path];
            list.execute(params![
                file.project,
                file.path,
                row.paths,
                self.at,
                self.worktree
            ])?;
            drop_packages.execute(id)?;
            unbind.execute(id)?;
            let (Some(key), Some(walk)) = (&row.key, &row.walk) else {
                continue;
            };
            let env = &self.projects[&file.project].hash;
            let inserted = insert.execute(params![
                file.project,
                file.path,
                key,
                env,
                walk.bytes,
                self.at
            ])?;
            prune.execute([&file.project, &file.path, key])?;
            if !row.has_view {
                continue;
            }
            // A peer may have stored a different graph at this digest. First walk wins,
            // but its presence is not proof that it wrote this particular closure.
            if inserted == 0 {
                let mut found = stored.query([&file.project, &file.path, key, env])?;
                let Some(existing) = found.next()? else {
                    continue;
                };
                if sha256(&[existing.get_ref(0)?.as_blob()?]) != walk.bytes_hash {
                    continue;
                }
            }
            bind.execute(params![
                file.project,
                file.path,
                key,
                walk.hash,
                self.at,
                self.worktree,
                self.at
            ])?;
        }
        for project in self.projects.keys() {
            tx.execute(
                "DELETE FROM environment_walks WHERE project=?1
                 AND environment NOT IN (SELECT hash FROM worktree_environment_hashes WHERE project=?1)
                 AND environment NOT IN (SELECT environment FROM test_file_imports WHERE project=?1)",
                [project],
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
