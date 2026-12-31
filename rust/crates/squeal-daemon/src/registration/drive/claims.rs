//! The same Main writer lock guards native dispatch and the CLI's one-shot
//! ask. Never send a host request before its exact selected keys commit.
use super::*;
use crate::{
    journal::queue::{Request, Step},
    writer::{Effect, Job, Priority},
};

use rusqlite::OptionalExtension;
use squeal_scheduler::Peer;
use squeal_store::repos::{HEARTBEAT_GRACE_INTERVALS, TestFileRef};

enum Answer {
    Send(bool, Vec<(TestFileRef, String)>),
    Again(Vec<(TestFileRef, String, Peer)>),
}

const STORED: &str = "SELECT run_id FROM results WHERE key=? LIMIT 1";
const RUNNING: &str = "SELECT k.worktree_id, coalesce(w.daemon_socket IS NOT NULL AND
    w.daemon_heartbeat_interval_ms>0 AND w.daemon_heartbeat_at>=?3-?4*w.daemon_heartbeat_interval_ms,0)
    FROM main.test_file_keys r CROSS JOIN test_file_keys k USING(worktree_id,project,path)
    JOIN worktrees w ON w.id=k.worktree_id WHERE r.key=?1 AND k.key=?1 AND k.pending='running' AND k.worktree_id<>?2";

#[derive(Default)]
pub(super) struct Claims {
    pending: Option<(u64, Request<Answer>)>,
    active: Vec<Active>,
}

/// On loss of the owner the same guard publishes a release. This is only
/// a scheduling hint: the next start still has to win the transaction.
struct Active {
    seq: u64,
    root: Arc<str>,
    writer: crate::writer::Writer,
    keys: Vec<(TestFileRef, String)>,
}
impl Drop for Active {
    fn drop(&mut self) {
        self.writer.stored().announce(
            &self.root,
            std::mem::take(&mut self.keys),
            false,
            Some(false),
        );
    }
}

impl Claims {
    pub fn still(&self) -> bool {
        self.pending.is_none()
    }
    pub fn tick(&mut self, pool: &Pool, e: &mut WorktreeEngine) -> io::Result<()> {
        self.active.retain(|a| e.owns_claim(a.seq));
        // Never rotate a sibling into a pending journal token.
        if e.pending().is_some() {
            return Ok(());
        }
        let (seq, write) = if let Some(pair) = self.pending.take() {
            pair
        } else if let Some((seq, keys)) = e.pending_claim() {
            let root = e.worktree().to_owned();
            let probes: Vec<_> = keys
                .iter()
                .filter_map(|(file, key)| {
                    let (wait, checked) = e.share_claim(file, key)?;
                    Some((file.clone(), wait, checked))
                })
                .collect();
            // Native owners hold the per-root singleton, not a TS socket.
            // Snapshot before submitting: the writer takes no pool lock.
            let live: std::collections::HashSet<_> = pool
                .roots
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, seat)| seat.is_none())
                .map(|(id, _)| id.clone())
                .collect();
            let now = epoch()?;
            let write = Job::journal(root.clone(), Priority::Edit, move |tx, _| {
                if !probes.is_empty() {
                    let mut stored = tx.prepare(STORED)?;
                    let mut running = tx.prepare(RUNNING)?;
                    let mut held = Vec::new();
                    for (file, wait, checked) in &probes {
                        let key = &keys[file];
                        let run: Option<String> =
                            stored.query_row([key], |r| r.get(0)).optional()?;
                        if let Some(run) = run {
                            if Some(&run) != checked.as_ref() {
                                held.push((file.clone(), key.clone(), Peer::Stored(run)));
                            }
                        } else if *wait {
                            let mut rows =
                                running.query((key, &root, now, HEARTBEAT_GRACE_INTERVALS))?;
                            while let Some(row) = rows.next()? {
                                if row.get::<_, bool>(1)?
                                    || live.contains(row.get_ref(0)?.as_str()?)
                                {
                                    held.push((
                                        file.clone(),
                                        key.clone(),
                                        Peer::Running(row.get(0)?),
                                    ));
                                    break;
                                }
                            }
                        }
                    }
                    if !held.is_empty() {
                        return Ok((Answer::Again(held), Effect::Unchanged));
                    }
                }
                let mut stmt = tx.prepare(
                    "UPDATE main.test_file_keys SET pending='running'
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
                    Answer::Send(
                        claimed,
                        dirty.iter().map(|f| (f.clone(), keys[f].clone())).collect(),
                    ),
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
            Step::Pending(next) => self.pending = Some((seq, next)),
            Step::Committed(Answer::Send(claimed, keys)) => {
                e.send_prepared(seq, claimed)?;
                if !keys.is_empty() && e.owns_claim(seq) {
                    let root: Arc<str> = e.worktree().into();
                    pool.writer
                        .stored()
                        .announce(&root, keys.clone(), false, Some(true));
                    self.active.push(Active {
                        seq,
                        keys,
                        root,
                        writer: pool.writer.clone(),
                    });
                }
            }
            Step::Committed(Answer::Again(held)) => e.repick(seq, held)?,
        }
        Ok(())
    }
}

pub(in crate::registration) fn clear(pool: &Pool, root: &str) -> io::Result<()> {
    let root = root.to_owned();
    let job = Job::new(root.clone(), Priority::Ledger, move |tx| {
        notes::set(tx, &format!("claim-wait:{root}"), "")?;
        if tx.execute(
            "UPDATE main.test_file_keys SET pending=NULL WHERE worktree_id=? AND pending='running'",
            [&root],
        )? != 0
        {
            crate::results::reclassify(tx, &root, &[])?;
        }
        Ok(())
    });
    Request::new(job.declared(|| Effect::Worktree)).wait(&pool.writer)
}
