//! The last run of a test file that keeps no result (032-875). The daemon
//! stores what a run saw with the key that proves it, and here with none.
use crate::{model::Validity, reads::query};
use squeal_json::{Value, array, parse, to_string};
use squeal_store::repos::TestFileRef;
use squeal_store::{Snapshot, StoreError};

/// The meta row in which the daemon keeps the last run of a file.
pub fn last_run_key(wt: &str, file: &TestFileRef) -> String {
    let id = to_string(&array![wt, &file.project, &file.path]);
    format!("dev.results.{id}")
}

/// A last run that has no key. Its known outcomes are then what that run saw;
/// an `unknown` one is no outcome.
pub struct Unsaved {
    pub revision: i64,
    /// The file's key when the run ended.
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
    Ok(record
        .filter(|r| r.get("key").is_some_and(Value::is_null))
        .and_then(|r| {
            Some(Unsaved {
                revision: r["revision"].as_i64()?,
                seen_at: r["seenAt"].as_str().map(str::to_owned),
            })
        }))
}

impl Unsaved {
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
