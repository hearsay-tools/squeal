//! The last run of a test file that keeps no result (032-875). The daemon
//! stores what a run saw with the key that proves it, and here with none.
use crate::{model::Validity, reads::query};
use rusqlite::{Rows, types::ValueRef};
use squeal_json::{Value, array, parse, to_string};
use squeal_store::repos::TestFileRef;
use squeal_store::{Snapshot, StoreError};

/// The meta row in which the daemon keeps the last run of a file.
pub fn last_run_key(wt: &str, file: &TestFileRef) -> String {
    let id = to_string(&array![wt, &file.project, &file.path]);
    format!("dev.results.{id}")
}

// Include every observed column, not validity or pending_phase: only those
// two are derived again at each new inventory. Use the same projection at
// commit and recovery, including SQLite's actual REAL and TEXT encodings.
/// What the last run of a file said, as the store has it.
pub const LAST_RUN_ROWS: &str =
    "SELECT s.check_id,c.kind,c.full_name,s.outcome,s.duration_ms,s.location_path,
    s.location_line,s.location_column,s.summary,s.fingerprint,s.observed_at,s.commit_sha,
    s.origin_kind,s.origin_worktree,s.origin_commit
    FROM checks c CROSS JOIN known_states s ON s.worktree_id=? AND s.check_id=c.id
    WHERE c.project=? AND c.test_path=? AND c.kind IN ('test','file') ORDER BY c.kind,c.full_name";

/// Of `LAST_RUN_ROWS`. The stable release writes newer ones and leaves the record
/// of the last run alone, which then says nothing about them (032-1333).
pub fn last_run_sum(mut rows: Rows<'_>) -> rusqlite::Result<String> {
    let mut all = vec![];
    while let Some(row) = rows.next()? {
        for i in 0..row.as_ref().column_count() {
            let (tag, bytes) = match row.get_ref(i)? {
                ValueRef::Null => (b'N', vec![]),
                ValueRef::Integer(n) => (b'I', n.to_le_bytes().to_vec()),
                ValueRef::Real(n) => (b'R', n.to_le_bytes().to_vec()),
                ValueRef::Text(s) | ValueRef::Blob(s) => (b'T', s.to_vec()),
            };
            all.push(tag);
            all.extend((bytes.len() as u64).to_le_bytes());
            all.extend(bytes);
        }
    }
    Ok(squeal_keys::digest::sha256_hex(&[&all]))
}

/// A last run that has no key. Its known outcomes are then what that run saw;
/// an `unknown` one is no outcome.
pub struct Unsaved {
    pub revision: i64,
    /// The file's key when the run ended. Then the rows are of this run too.
    seen_at: Option<String>,
}

/// The file's last run, if that run has no key.
pub fn unsaved_run(
    s: &Snapshot<'_>,
    wt: &str,
    file: &TestFileRef,
) -> Result<Option<Unsaved>, StoreError> {
    let row = s.meta(&last_run_key(wt, file))?;
    // `<digest>:<record>`.
    let record = row
        .as_deref()
        .and_then(|raw| raw.split_once(':'))
        .and_then(|(_, body)| parse(body).ok());
    let Some(record) = record.filter(|r| r.get("key").is_some_and(Value::is_null)) else {
        return Ok(None);
    };
    if let Some(sum) = record["rows"].as_str() {
        let mut read = (s.connection().prepare(LAST_RUN_ROWS)).map_err(|e| s.error(e))?;
        let rows = read.query((wt, file.project.as_str(), file.path.as_str()));
        if rows.and_then(last_run_sum).map_err(|e| s.error(e))? != sum {
            return Ok(None);
        }
    }
    Ok(Some(record).and_then(|r| {
        Some(Unsaved {
            revision: r["revision"].as_i64()?,
            seen_at: (r["rows"].as_str().and(r["seenAt"].as_str())).map(str::to_owned),
        })
    }))
}

impl Unsaved {
    /// Whether a state with this revision is what the run said. One that moved its
    /// own inputs began at an earlier revision than its failure has.
    pub fn wrote(&self, observed_at: Option<i64>) -> bool {
        self.seen_at.is_some() || Some(self.revision) == observed_at
    }

    /// How much the failures of this run say now (032-1333). No key proves them,
    /// so the store has them as stale, or as pending with a next run ahead. They
    /// are as good as new while nothing has changed since but what the run wrote.
    pub fn validity(
        &self,
        s: &Snapshot<'_>,
        wt: &str,
        file: &TestFileRef,
        stored: Validity,
    ) -> Result<Validity, StoreError> {
        if self.seen_at.is_none() || !matches!(stored, Validity::Stale | Validity::Pending) {
            return Ok(stored);
        }
        let keys = query(
            s,
            "SELECT key FROM test_file_keys
             WHERE worktree_id = ?1 AND project = ?2 AND path = ?3",
            (wt, file.project.as_str(), file.path.as_str()),
            |c| c.text_or_null("key"),
        )?;
        let stands = keys.first() == Some(&self.seen_at);
        Ok(if stands { Validity::Current } else { stored })
    }
}
