//! Stored results as status reads them (`ResultsRepository.listForCheck`, `byKey`), and how a
//! result's fingerprint is compared with a state's (`fingerprintOf`, `sameFingerprint`).

use squeal_json::Value;
use squeal_keys::failure::{Cause, CheckError, Phase, SourceLocation, describe_failure};
use squeal_keys::volatile::{TempRoots, VtPattern};
use squeal_store::{Snapshot, StoreError};

use crate::model::{CheckId, Location, Outcome};
use crate::reads::{CHECK_COLUMNS, Cols, query};

/// How a stored fingerprint is read again: the temp roots masked under the current rules
/// (`renormalizeFingerprint`) and the Node whose terminal-control pattern the store's daemon
/// strips messages with (`describeFailure`).
pub struct FingerprintRules {
    pub roots: TempRoots,
    pub vt: VtPattern,
}

impl FingerprintRules {
    /// `renormalizeFingerprint`: the text before the last ` @ ` normalized until it stays.
    fn renormalize(&self, fingerprint: &str) -> String {
        let Some(at) = fingerprint.rfind(" @ ") else {
            return fingerprint.to_owned();
        };
        let mut text = fingerprint[..at].to_owned();
        loop {
            let next = self.roots.normalize(&text);
            if next == text {
                break;
            }
            text = next;
        }
        format!("{text}{}", &fingerprint[at..])
    }

    /// `sameFingerprint`.
    pub fn same(&self, a: Option<&str>, b: Option<&str>) -> bool {
        match (a, b) {
            (None, None) => true,
            (Some(a), Some(b)) => a == b || self.renormalize(a) == self.renormalize(b),
            _ => false,
        }
    }

    /// `fingerprintOf`: a failure's stored fingerprint, else the one its errors describe.
    pub fn of(&self, result: &ResultRow) -> Option<String> {
        if result.outcome != Outcome::Fail {
            return None;
        }
        if let Some(fingerprint) = &result.fingerprint {
            return Some(fingerprint.clone());
        }
        let errors: Vec<CheckError> = result.errors.iter().map(check_error).collect();
        let fallback = result.location.as_ref().map(source_location);
        Some(describe_failure(&self.roots, self.vt, &errors, fallback.as_ref()).fingerprint)
    }
}

/// A `results` row with its check and failure text (`ResultRecord`).
pub struct ResultRow {
    pub check: CheckId,
    pub key: String,
    pub outcome: Outcome,
    pub location: Option<Location>,
    pub fingerprint: Option<String>,
    pub errors: Vec<Value>,
    pub worktree_id: String,
    pub revision: i64,
    pub commit: Option<String>,
    pub run_id: String,
    pub recorded_at: i64,
}

fn result_row(c: &Cols<'_, '_, '_>) -> Result<ResultRow, StoreError> {
    let errors = match c.text_or_null("errors")? {
        None => Vec::new(),
        Some(_) => match c.json("errors")? {
            Value::Array(items) => items,
            _ => Vec::new(),
        },
    };
    Ok(ResultRow {
        check: c.check()?,
        key: c.text("key")?,
        outcome: c.one_of("outcome", |t| match t {
            "pass" | "fail" | "skip" => Outcome::of(t),
            _ => None,
        })?,
        location: c.location("location_")?,
        fingerprint: c.text_or_null("fingerprint")?,
        errors,
        worktree_id: c.text("worktree_id")?,
        revision: c.int("revision")?,
        commit: c.text_or_null("commit_sha")?,
        run_id: c.text("run_id")?,
        recorded_at: c.int("recorded_at")?,
    })
}

fn results_sql(tail: &str) -> String {
    format!(
        "SELECT r.key, r.outcome, r.location_path, r.location_line, r.location_column,
           r.fingerprint, r.worktree_id, r.revision, r.commit_sha, r.run_id, r.recorded_at,
           f.errors AS errors, {CHECK_COLUMNS}
         FROM results r JOIN checks c ON c.id = r.check_id
         LEFT JOIN failure_texts f ON f.id = r.failure_id {tail}"
    )
}

/// `results.listForCheck(check, MAX_SAFE_INTEGER)`: newest first.
pub fn results_for_check(s: &Snapshot<'_>, check: &CheckId) -> Result<Vec<ResultRow>, StoreError> {
    let sql = results_sql(
        "WHERE c.project = ?1 AND c.test_path = ?2 AND c.kind = ?3 AND c.full_name = ?4
         ORDER BY r.recorded_at DESC, r.rowid DESC",
    );
    let name = check.full_name.as_deref().unwrap_or("");
    let params = (&check.project, &check.test_path, check.kind.as_str(), name);
    query(s, &sql, params, result_row)
}

/// `results.byKey(key, 0)`: no write.
pub fn results_by_key(s: &Snapshot<'_>, key: &str) -> Result<Vec<ResultRow>, StoreError> {
    let sql = results_sql("WHERE r.key = ?1 ORDER BY c.project, c.test_path, c.kind, c.full_name");
    query(s, &sql, [key], result_row)
}

fn source_location(l: &Location) -> SourceLocation {
    SourceLocation {
        path: l.path.clone(),
        line: l.line,
        column: l.column,
    }
}

/// A stored `CheckError`, as `describeFailure` reads it.
fn check_error(value: &Value) -> CheckError {
    let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).unwrap_or("").to_owned();
    let optional = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
    let causes = value
        .get("causes")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |causes| {
            causes
                .iter()
                .map(|c| Cause {
                    message: text(c, "message"),
                    code: c.get("code").and_then(Value::as_str).map(str::to_owned),
                })
                .collect()
        });
    let phase = value
        .get("phase")
        .and_then(Value::as_str)
        .and_then(|p| match p {
            "load" => Some(Phase::Load),
            "after-tests" => Some(Phase::AfterTests),
            "setup" => Some(Phase::Setup),
            _ => None,
        });
    CheckError {
        name: text(value, "name"),
        message: text(value, "message"),
        location: value
            .get("location")
            .and_then(Location::from_json)
            .as_ref()
            .map(source_location),
        diff: optional("diff"),
        code: optional("code"),
        causes,
        phase,
        recorder: optional("recorder"),
    }
}
