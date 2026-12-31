//! The last run of a test file that keeps no result (032-875). The daemon
//! stores what a run saw with the key that proves it, and here with none.
use squeal_json::{Value, array, parse, to_string};
use squeal_store::repos::TestFileRef;
use squeal_store::{Snapshot, StoreError};

/// The meta row in which the daemon keeps the last run of a file.
pub fn last_run_key(wt: &str, file: &TestFileRef) -> String {
    let id = to_string(&array![wt, &file.project, &file.path]);
    format!("dev.results.{id}")
}

/// The revision of the file's last run, if that run has no key, and whether it
/// ran on another machine. Its known outcomes are then what that run saw; an
/// `unknown` one is no outcome.
pub fn unsaved_run(
    s: &Snapshot<'_>,
    wt: &str,
    file: &TestFileRef,
) -> Result<Option<(i64, bool)>, StoreError> {
    let row = s.meta(&last_run_key(wt, file))?;
    // `<digest>:<record>`.
    let record = row
        .as_deref()
        .and_then(|raw| raw.split_once(':'))
        .and_then(|(_, body)| parse(body).ok());
    Ok(record
        .filter(|r| r.get("key").is_some_and(Value::is_null))
        .and_then(|r| Some((r["revision"].as_i64()?, r["remote"].as_str().is_some()))))
}
