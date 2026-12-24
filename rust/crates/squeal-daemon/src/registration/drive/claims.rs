//! The same Main writer lock guards native dispatch and the CLI's one-shot
//! ask. Never send a host request before its exact selected keys commit.
use super::*;
use crate::{
    journal::queue::{Request, Step},
    writer::{Effect, Job, Priority},
};

#[derive(Default)]
pub(super) struct Claims(Option<(u64, Request<bool>)>);

impl Claims {
    pub fn still(&self) -> bool {
        self.0.is_none()
    }
    pub fn tick(&mut self, pool: &Pool, e: &mut WorktreeEngine) -> io::Result<()> {
        // Never rotate a sibling into a pending journal token.
        if e.pending().is_some() {
            return Ok(());
        }
        let (seq, write) = if let Some(pair) = self.0.take() {
            pair
        } else if let Some((seq, keys)) = e.pending_claim() {
            let root = e.worktree().to_owned();
            let write = Job::journal(root.clone(), Priority::Edit, move |tx, _| {
                let mut stmt = tx.prepare(
                    "UPDATE test_file_keys SET pending='running'
                    WHERE worktree_id=? AND project=? AND path=? AND key=?",
                )?;
                let mut dirty = vec![];
                let mut claimed = true;
                for (file, key) in &keys {
                    if stmt.execute((&root, &file.project, &file.path, key))? == 1 {
                        dirty.push(file.clone());
                    } else {
                        // Unmade inputs have no reusable key and cannot be asked.
                        claimed &= tx
                            .prepare(
                                "SELECT 1 FROM test_file_keys WHERE worktree_id=?
                            AND project=? AND path=? AND key IS NULL",
                            )?
                            .exists((&root, &file.project, &file.path))?;
                    }
                }
                Ok((
                    claimed,
                    Effect::Files {
                        dirty,
                        inventory: None,
                    },
                ))
            });
            (seq, Request::new(write))
        } else {
            return Ok(());
        };
        match write.poll(&pool.writer)? {
            Step::Pending(next) => self.0 = Some((seq, next)),
            Step::Committed(claimed) => e.send_prepared(seq, claimed)?,
        }
        Ok(())
    }
}

pub(in crate::registration) fn clear(pool: &Pool, root: &str) -> io::Result<()> {
    let root = root.to_owned();
    Request::new(Job::new(root.clone(), Priority::Ledger, move |tx| {
        if tx.execute(
            "UPDATE test_file_keys SET pending=NULL WHERE worktree_id=? AND pending='running'",
            [&root],
        )? != 0
        {
            crate::results::reclassify(tx, &root, &[])?;
        }
        Ok(())
    }))
    .wait(&pool.writer)
}
