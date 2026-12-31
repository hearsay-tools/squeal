//! Keys that another worktree's news took, though they stand here (032-1220).
//! Their lists have the new names from now on, as after a whole inventory.
use super::{
    File, Mirror, TestFileRef,
    made::Made,
    own::Published,
    rows::{Rows, Source},
};
use rusqlite::{Result, Transaction, params};
use squeal_engine::{
    assembly::{Stands, WorktreeEngine},
    keying::Index,
};
use std::{collections::HashMap, io};

pub(crate) struct Kept {
    worktree: String,
    revision: i64,
    at: i64,
    /// By project.
    environments: HashMap<String, String>,
    files: Vec<(TestFileRef, File)>,
}

impl Kept {
    pub fn capture(
        engine: &WorktreeEngine,
        index: &Index,
        files: &[Stands],
        at: i64,
        made: &mut Made,
    ) -> io::Result<Self> {
        let ledger = engine.ledger();
        for Stands { file, names } in files {
            made.grow(ledger, file, names)?;
        }
        let mut rows = vec![];
        for Stands { file, .. } in files {
            let key = index.get(ledger, file);
            let key = key.ok_or_else(|| io::Error::other(format!("missing key for {file:?}")))?;
            let usable = engine.keyed(file, key);
            let walk = key.imports.as_ref().filter(|_| usable);
            let walk = walk.map(|imports| key.pack.get(|| made.pack(ledger, imports)));
            let running = (engine.live_claims()).any(|(f, k)| f == file && k == key.key);
            let queued = engine.owes(file, usable.then_some(&key.key));
            let row = File {
                pending: match (running, queued) {
                    (true, _) => Some("running"),
                    (_, true) => Some("queued"),
                    _ => None,
                },
                key: usable.then(|| key.key.clone()),
                never: None,
                paths: made.paths(file),
                walk: walk.transpose()?,
                has_view: key.view.is_some(),
            };
            rows.push((file.clone(), row));
        }
        let projects = index.projects.iter();
        Ok(Self {
            worktree: engine.worktree().into(),
            revision: ledger.number(),
            at,
            environments: projects
                .map(|(name, p)| (name.clone(), p.environment.hash.clone()))
                .collect(),
            files: rows,
        })
    }

    pub fn files(&self) -> impl Iterator<Item = &TestFileRef> {
        self.files.iter().map(|(file, _)| file)
    }

    /// Those that the store had a key of.
    pub fn keyed(&self) -> impl Iterator<Item = &TestFileRef> {
        let keyed = self.files.iter().filter(|(_, row)| row.key.is_some());
        keyed.map(|(file, _)| file)
    }

    /// The files that have their key again: not those in `left`. Every list is
    /// the new one, since the engine has the names.
    pub fn write(&self, tx: &Transaction<'_>, left: &[TestFileRef]) -> Result<Vec<TestFileRef>> {
        crate::results::settle(tx, &self.worktree)?;
        let mut mirror = Mirror::take(tx)?;
        let mut keys = tx.prepare(
            "UPDATE main.test_file_keys SET key=?4,pending=?5
             WHERE worktree_id=?1 AND project=?2 AND path=?3 AND key IS NULL",
        )?;
        let environments = self.environments.iter();
        let from = Source {
            worktree: &self.worktree,
            at: self.at,
            environments: environments
                .map(|(n, h)| (n.as_str(), h.as_str()))
                .collect(),
        };
        // Like a part of an inventory: a new name makes another list, which
        // this worktree takes. One that a peer holds unchanged stays with it.
        let of = (self.worktree.as_str(), self.revision, self.at);
        let published = Published::new(tx, of, self.files(), false)?;
        let mut rows = Rows::new(tx, from, published)?;
        let mut back = vec![];
        for (file, row) in &self.files {
            if let Some(key) = &row.key
                && !left.contains(file)
                && keys.execute(params![
                    self.worktree,
                    file.project,
                    file.path,
                    key,
                    row.pending
                ])? != 0
            {
                back.push(file.clone());
            }
            // A sweep can have dropped the walk while no key named it.
            rows.last(&mut mirror, file, row)?;
        }
        mirror.keep(tx)?;
        Ok(back)
    }
}
