//! Another worktree's run of a key (C7's claim: `claimantOf`, `src/core/status/open-runs.ts`;
//! `TestFileKeyRepo.claimed`), the bounds status names for a claim and a runner part
//! (`claimBoundMs`, `src/core/scheduler/claims.ts`; `runnerPartBoundMs`, `runner-work-bound.ts`),
//! and the retry requests this worktree's daemon queued (`retriedRuns`, `retried.ts`).

use squeal_json::Value;
use squeal_store::{Snapshot, StoreError};

use crate::model::TestFileRef;
use crate::reads::query;
use crate::retries::record_file;

/// `CLAIM_GRACE_MS`.
const CLAIM_GRACE_MS: i64 = 6_000;
/// `CLAIM_UNBOUNDED_MS`: the waiter's bound on a claim with no run timeout.
const CLAIM_UNBOUNDED_MS: i64 = 600_000;
/// `RUNNER_PART_MARGIN_MS`.
const RUNNER_PART_MARGIN_MS: i64 = 60_000;
/// `HEARTBEAT_GRACE_INTERVALS`.
const HEARTBEAT_GRACE_INTERVALS: i64 = 2;

/// `claimBoundMs(timeoutMs)`.
pub fn claim_bound_ms(timeout_ms: Option<f64>) -> f64 {
    timeout_ms.map_or(CLAIM_UNBOUNDED_MS as f64, |t| t + CLAIM_GRACE_MS as f64)
}

/// `runnerPartBoundMs(timeoutMs)`.
pub fn runner_part_bound_ms(timeout_ms: Option<f64>) -> f64 {
    timeout_ms.unwrap_or(CLAIM_UNBOUNDED_MS as f64)
        + CLAIM_GRACE_MS as f64
        + RUNNER_PART_MARGIN_MS as f64
}

/// `claimantOf(store, worktreeId, ref, key, now)`: the root of the other worktree whose live
/// daemon runs `key` now; `None` when none does. TypeScript also reads the claimant's open run of
/// `file`, which no caller of status reads.
pub fn claimant_of(
    s: &Snapshot<'_>,
    wt: &str,
    file: &TestFileRef,
    key: &str,
    now: i64,
) -> Result<Option<String>, StoreError> {
    let claimed = query(
        s,
        "SELECT 1 AS one FROM main.test_file_keys r
         CROSS JOIN test_file_keys k USING (worktree_id, project, path)
         JOIN worktrees w ON w.id = k.worktree_id
         WHERE r.key = ?1 AND k.key = ?1 AND k.pending = 'running' AND k.worktree_id <> ?2
           AND w.daemon_socket IS NOT NULL
           AND w.daemon_heartbeat_at >= ?3 - ?4 * w.daemon_heartbeat_interval_ms LIMIT 1",
        (key, wt, now, HEARTBEAT_GRACE_INTERVALS),
        |c| c.int("one"),
    )?;
    if claimed.is_empty() {
        return Ok(None);
    }
    // `store.worktrees.list()`, by id: each with a daemon whose heartbeat is fresh.
    let others = query(
        s,
        "SELECT id, root, daemon_socket, daemon_heartbeat_at, daemon_heartbeat_interval_ms
         FROM worktrees ORDER BY id",
        [],
        |c| {
            let daemon = match c.text_or_null("daemon_socket")? {
                None => None,
                Some(_) => Some((
                    c.int("daemon_heartbeat_at")?,
                    c.int("daemon_heartbeat_interval_ms")?,
                )),
            };
            Ok((c.text("id")?, c.text("root")?, daemon))
        },
    )?;
    for (id, root, daemon) in others {
        let Some((heartbeat, interval)) = daemon.filter(|_| id != wt) else {
            continue;
        };
        // `heartbeatFresh`: the claim's own liveness, as `claimed` reads it.
        if now - heartbeat > HEARTBEAT_GRACE_INTERVALS * interval {
            continue;
        }
        let row = query(
            s,
            "SELECT key, pending FROM test_file_keys
             WHERE worktree_id = ?1 AND project = ?2 AND path = ?3",
            (id.as_str(), file.project.as_str(), file.path.as_str()),
            |c| Ok((c.text_or_null("key")?, c.text_or_null("pending")?)),
        )?;
        let Some((Some(at), Some(pending))) = row.into_iter().next() else {
            continue;
        };
        if at == key && pending == "running" {
            return Ok(Some(root));
        }
    }
    Ok(None)
}

/// `store.results.byKey(key, 0).length > 0`: a result is stored at `key`.
pub fn result_at(s: &Snapshot<'_>, key: &str) -> Result<bool, StoreError> {
    let found = query(
        s,
        "SELECT 1 AS one FROM results r JOIN checks c ON c.id = r.check_id WHERE r.key = ?1 LIMIT 1",
        [key],
        |c| c.int("one"),
    )?;
    Ok(!found.is_empty())
}

/// `retriedRuns(store, worktreeId)`: whether `file`'s queued run at `key` is a pending retry
/// request's that `wt`'s daemon claimed.
pub struct Retried<'r> {
    records: Vec<&'r Value>,
}

impl<'r> Retried<'r> {
    pub fn new(retries: &'r [Value], wt: &str) -> Self {
        let records = retries
            .iter()
            .filter(|r| r["end"].is_null() && r["claim"]["worktreeId"] == wt)
            .collect();
        Self { records }
    }

    pub fn at(&self, file: &TestFileRef, key: Option<&str>) -> bool {
        let Some(key) = key else {
            return false;
        };
        let id = file.id();
        self.records
            .iter()
            .any(|r| r["key"] == key && record_file(r).as_deref() == Some(id.as_str()))
    }
}
