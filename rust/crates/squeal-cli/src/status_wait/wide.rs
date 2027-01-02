//! What `decision.rs` counts for more than the selected files. The marker of the store
//! moves with each of these, but with every other result too, so a proof that does not
//! need the marker compares them (032-1395).
use super::*;
use squeal_store::{Snapshot, StoreError, failed_runners::FailedRunners};

/// In the order of the check's row. Few rows are no pass, and the index has only those.
const SETUPS: &str =
    "SELECT c.project,c.test_path,c.full_name,s.validity,s.summary,
    s.fingerprint,s.observed_at,s.commit_sha,s.origin_kind,s.origin_worktree,s.origin_commit,
    s.location_path,s.location_line,s.location_column FROM known_states s CROSS JOIN checks c ON c.id=s.check_id
    WHERE s.worktree_id=? AND s.outcome!='pass' AND s.outcome='fail' AND c.kind='setup'
    ORDER BY s.check_id";

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Wide {
    /// A project's setup that failed counts for each of its files.
    setups: Vec<Setup>,
    /// A runner that failed to list can have files that nobody knows of.
    runners: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Setup {
    project: String,
    path: String,
    current: bool,
    summary: String,
    /// Each column: when it was seen, where, and what it is.
    all: Vec<rusqlite::types::Value>,
}

impl Store {
    pub(super) fn wide(
        &self,
        db: &Snapshot<'_>,
        files: &[selection::File],
    ) -> Result<Wide, StoreError> {
        let read = || {
            let mut read = db.connection().prepare(SETUPS)?;
            let rows = read.query_map([&self.id], |row| {
                Ok(Setup {
                    project: row.get(0)?,
                    path: row.get(1)?,
                    current: row.get::<_, String>(3)? == "current",
                    summary: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
                    all: (0..row.as_ref().column_count())
                        .map(|i| row.get(i))
                        .collect::<Result<_, _>>()?,
                })
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
        };
        let mut setups = read().map_err(|e| db.error(e))?;
        setups.retain(|s| files.iter().any(|f| f.row.test_file.project == s.project));
        Ok(Wide {
            setups,
            runners: FailedRunners::read(db, &self.id)?.encode(),
        })
    }
}

impl Selection {
    /// Whether the printed status, which is read after the selection, says the same of
    /// what counts for more than the selected files.
    pub(super) fn told_by(&self, status: &Value) -> bool {
        let own = |c: &Value| {
            let mut files = self.files.iter();
            c["kind"] == "setup" && files.any(|f| c["project"] == f.row.test_file.project.as_str())
        };
        let told: Vec<_> = list(&status["knownFailures"])
            .iter()
            .filter(|f| f["validity"] == "current" && own(&f["check"]))
            .collect();
        let current: Vec<_> = self.wide.setups.iter().filter(|s| s.current).collect();
        let same = |s: &&Setup| {
            told.iter().any(|f| {
                f["check"]["project"] == s.project.as_str()
                    && f["check"]["testPath"] == s.path.as_str()
                    && f["summary"] == s.summary.as_str()
            })
        };
        // While packages are to be installed, no list counts as whole.
        !yes(&status["awaitingInstall"]) && told.len() == current.len() && current.iter().all(same)
    }
}

#[cfg(test)]
#[path = "wide_tests.rs"]
mod tests;
