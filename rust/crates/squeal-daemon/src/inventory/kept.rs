//! Keys that another worktree's news took, though they stand here (032-1220).
//! The list and the walk of such a file are in the store as they were.
use super::{Mirror, Packed, TestFileRef, capture::pack, walks};
use rusqlite::{Result, Transaction, params};
use squeal_engine::{assembly::WorktreeEngine, keying::Index};
use std::{io, sync::Arc};

pub(crate) struct Kept {
    worktree: String,
    at: i64,
    rows: Vec<Row>,
}

struct Row {
    file: TestFileRef,
    key: String,
    /// As a whole inventory writes it.
    pending: Option<&'static str>,
    environment: String,
    walk: Option<Arc<Packed>>,
}

impl Kept {
    pub fn capture(
        engine: &WorktreeEngine,
        index: &Index,
        files: &[TestFileRef],
        at: i64,
    ) -> io::Result<Self> {
        let ledger = engine.ledger();
        let mut rows = vec![];
        for file in files {
            let key = index.get(ledger, file);
            let key = key.ok_or_else(|| io::Error::other(format!("missing key for {file:?}")))?;
            let walk = key.imports.as_ref();
            let walk = walk.map(|imports| key.pack.get(|| pack(ledger, imports)));
            let running = (engine.live_claims()).any(|(f, k)| f == file && k == key.key);
            let queued = engine.owes(file, Some(&key.key));
            rows.push(Row {
                file: file.clone(),
                key: key.key.clone(),
                pending: match (running, queued) {
                    (true, _) => Some("running"),
                    (_, true) => Some("queued"),
                    _ => None,
                },
                environment: index.projects[&file.project].environment.hash.clone(),
                walk: walk.transpose()?,
            });
        }
        Ok(Self {
            worktree: engine.worktree().into(),
            at,
            rows,
        })
    }

    pub fn files(&self) -> impl Iterator<Item = &TestFileRef> {
        self.rows.iter().map(|row| &row.file)
    }

    /// Except those in `left`. The files that have their key again. A sweep can
    /// have dropped a walk while no key named it.
    pub fn write(&self, tx: &Transaction<'_>, left: &[TestFileRef]) -> Result<Vec<TestFileRef>> {
        let mirror = Mirror::take(tx)?;
        let mut keys = tx.prepare(
            "UPDATE test_file_keys SET key=?4,pending=?5
             WHERE worktree_id=?1 AND project=?2 AND path=?3 AND key IS NULL",
        )?;
        let mut walks = walks::Writer::new(tx)?;
        let mut back = vec![];
        for row in self.rows.iter().filter(|row| !left.contains(&row.file)) {
            let (file, key) = (&row.file, &row.key);
            let id = params![self.worktree, file.project, file.path, key, row.pending];
            if keys.execute(id)? == 0 {
                continue;
            }
            if let Some(walk) = &row.walk {
                walks.store((row.environment.as_str(), self.at), file, key, walk)?;
            }
            back.push(file.clone());
        }
        mirror.keep(tx)?;
        Ok(back)
    }
}
