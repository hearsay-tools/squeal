//! Capture the pending engine view before entering the main-store writer.
mod capture;
mod handover;
pub(crate) use handover::Handover;
pub(crate) mod kept;
mod lists;
pub(crate) mod made;
pub(crate) mod made_up;
mod mirror;
mod own;
pub(crate) use own::gone;
pub(crate) mod parts;
pub(crate) mod replay;
mod rows;
mod sets;
mod shared;
mod splice;
pub(crate) mod sweep;
mod walks;
pub(crate) mod withheld;
pub(crate) mod witness;
pub(crate) use mirror::forget;
pub(crate) use shared::Grown;
pub use shared::{Delta, Growth, Shared, load, stamp};

use mirror::Mirror;
use rusqlite::{Result, Transaction, params};
use squeal_engine::keying::Packed;
use squeal_json::{Value, to_string};
use squeal_store::{repos::TestFileRef, withdrawn};
use std::{collections::HashMap, sync::Arc};

/// One retryable full publication. Membership is local, closures and walks are not.
pub struct Inventory {
    tentative: bool,
    /// It says nothing of the tests it does not have (032-560).
    partial: bool,
    worktree: String,
    revision: i64,
    at: i64,
    projects: HashMap<String, Project>,
    files: HashMap<TestFileRef, File>,
    failed: withheld::Failed,
    runtime: Option<String>,
}

struct Project {
    hash: String,
    descriptor: String,
    files: String,
    roots: String,
    imports: Arc<Packed>,
}

struct File {
    pending: Option<&'static str>,
    key: Option<String>,
    /// Why no result of it is ever saved, as it is listed now.
    never: Option<String>,
    paths: made::Paths,
    walk: Option<Arc<Packed>>,
    has_view: bool,
}

impl Inventory {
    /// A whole publication in one transaction. Reclassify known states against these
    /// key rows and process the returned removals before committing. Never ack on error.
    pub fn replace(&self, tx: &Transaction<'_>) -> Result<Vec<TestFileRef>> {
        self.prepare(tx, 0, parts::far())?;
        let (removed, _) = self.replace_tracked(tx)?;
        self.sweep_all(tx)?;
        Ok(removed)
    }

    /// The transaction that makes this inventory current. It is complete by
    /// itself: `prepare` only leaves it less to write.
    pub(crate) fn replace_tracked(
        &self,
        tx: &Transaction<'_>,
    ) -> Result<(Vec<TestFileRef>, Vec<TestFileRef>)> {
        // Compare with the rows as they are. A first part lifts only its own.
        let kept = if self.partial {
            crate::results::settle(tx, &self.worktree)?;
            false
        } else {
            withdrawn::end(tx, &self.worktree)?
        };
        let mut mirror = Mirror::take(tx)?;
        self.environments(tx)?;
        let files = self.sorted();
        let mut dirty = Vec::new();
        let removed = self.membership(tx, &files, &mut dirty, &mut mirror, kept)?;
        if !self.partial {
            let key = format!("runtimeFiles.{}", self.worktree);
            if let Some(record) = &self.runtime {
                tx.execute(
                    "INSERT INTO meta(key,value) VALUES (?,?) ON CONFLICT(key)
                    DO UPDATE SET value=excluded.value WHERE value<>excluded.value",
                    (&key, record),
                )?;
            } else {
                tx.execute("DELETE FROM meta WHERE key=?", [key])?;
            }
            let withheld =
                self.failed
                    .apply_into(tx, &self.worktree, self.revision, &mut mirror)?;
            mirror.loosen(&withheld);
            dirty.extend(withheld);
        }
        if !self.tentative {
            self.closures(tx, &files, &mut mirror)?;
            let rows = files.iter();
            crate::results::unresolved::listed(
                tx,
                &self.worktree,
                (self.revision, self.at),
                None,
                rows.map(|(f, row)| (*f, row.key.is_some(), row.never.as_deref())),
            )?;
        }
        mirror.keep(tx)?;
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
                walk.execute(params![
                    name,
                    p.hash,
                    p.files,
                    p.roots,
                    p.imports.bytes,
                    self.at
                ])?;
            }
        }
        if self.partial {
            return Ok(());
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
        mirror: &mut Mirror,
        kept: bool,
    ) -> Result<Vec<TestFileRef>> {
        let mut current = tx.prepare(
            "SELECT project,path,key,revision,pending FROM test_file_keys
             WHERE worktree_id=? ORDER BY project,path",
        )?;
        let mut rows = current.query([&self.worktree])?;
        let mut removed = Vec::new();
        let mut changed = Vec::new();
        let mut handover = Handover::default();
        let mut next = files.iter().copied().peekable();
        while let Some(row) = rows.next()? {
            let project = row.get_ref(0)?.as_str()?;
            let path = row.get_ref(1)?.as_str()?;
            let id = (project, path);
            while let Some(pair) = next.next_if(|(f, _)| (f.project.as_str(), f.path.as_str()) < id)
            {
                dirty.push(pair.0.clone());
                changed.push((pair, None));
            }
            let Some((file, entry)) =
                next.next_if(|(f, _)| (f.project.as_str(), f.path.as_str()) == id)
            else {
                // `failed.apply` handles the files of a failed runner.
                if !self.partial && !self.failed.covers(project) {
                    let file = TestFileRef::new(project, path);
                    mirror.moved(&file, row.get_ref(2)?.as_str_or_null()?, None);
                    removed.push(file);
                }
                continue;
            };
            let old = row.get_ref(2)?.as_str_or_null()?;
            if row.get_ref(4)?.as_str_or_null()? != entry.pending || old != entry.key.as_deref() {
                if old != entry.key.as_deref() {
                    if (self.tentative || kept) && old.is_some() {
                        handover.file(tx, &self.worktree, project, path)?;
                    }
                    mirror.moved(file, old, entry.key.as_deref());
                }
                dirty.push(file.clone());
                changed.push(((file, entry), None));
            } else {
                if entry.key.is_none() {
                    dirty.push(file.clone());
                }
                // Else `listed` below gives it this revision. What settles a row
                // that waits for a key or a result looks for the row's own
                // (`results::apply_with_looks`, `dormant::adopt_inventory`).
                let open = self.partial || entry.key.is_none() || entry.pending.is_some();
                let revision = row.get::<_, i64>(3)?;
                if open && revision != self.revision {
                    changed.push(((file, entry), Some(revision)));
                }
            }
        }
        let mut delete = tx.prepare(
            "DELETE FROM main.test_file_keys WHERE worktree_id=? AND project=? AND path=?",
        )?;
        for file in &removed {
            handover.file(tx, &self.worktree, &file.project, &file.path)?;
            delete.execute([&self.worktree, &file.project, &file.path])?;
        }
        let mut upsert = tx.prepare(
            "INSERT INTO main.test_file_keys(worktree_id,project,path,key,revision,pending)
            VALUES (?,?,?,?,?,?) ON CONFLICT(worktree_id,project,path) DO UPDATE SET
            key=excluded.key,revision=excluded.revision,pending=excluded.pending",
        )?;
        changed.extend(next.map(|pair| {
            dirty.push(pair.0.clone());
            (pair, None)
        }));
        // Only the revision moved: the index of the keys stays as it is.
        let mut revise = tx.prepare(
            "UPDATE main.test_file_keys SET revision=? WHERE worktree_id=? AND project=?
             AND path=? AND revision=? AND key IS ? AND pending IS ?",
        )?;
        for ((file, row), previous) in changed {
            if let Some(revision) = previous
                && revise.execute(params![
                    self.revision,
                    self.worktree,
                    file.project,
                    file.path,
                    revision,
                    row.key,
                    row.pending
                ])? == 1
            {
                continue;
            }
            upsert.execute(params![
                self.worktree,
                file.project,
                file.path,
                row.key,
                self.revision,
                row.pending
            ])?;
        }
        if !self.partial {
            crate::ledger::listed(tx, &self.worktree, self.revision)?;
        }
        handover.finish_into(tx, mirror)?;
        Ok(removed)
    }

    fn closures(
        &self,
        tx: &Transaction<'_>,
        files: &[(&TestFileRef, &File)],
        mirror: &mut Mirror,
    ) -> Result<()> {
        // A post-walk view alone cannot prove the before/after equality for an own walk.
        if self.partial {
            let mut own = tx.prepare(
                "DELETE FROM test_file_own_walks WHERE worktree_id=? AND project=? AND path=?",
            )?;
            for (file, _) in files {
                own.execute([&self.worktree, &file.project, &file.path])?;
            }
        } else {
            tx.execute(
                "DELETE FROM test_file_own_walks WHERE worktree_id=?",
                [&self.worktree],
            )?;
        }
        let mut rows = rows::Rows::new(tx, self.source(), own::Published::of(tx, self)?)?;
        for &(file, row) in files {
            rows.last(mirror, file, row)?;
        }
        if !self.partial {
            rows.whole(&self.files);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
thread_local! {
    pub(crate) static LOADS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
