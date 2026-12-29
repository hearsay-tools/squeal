//! Stored results as status reads them (`ResultsRepository.listForCheck`, `byKey`), and how a
//! result's fingerprint is compared with a state's (`fingerprintOf`, `sameFingerprint`).

use squeal_json::{JsString, Value};
use squeal_keys::failure::{CheckError, SourceLocation, describe_failure};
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
    /// `sameFingerprint`.
    pub fn same(&self, a: Option<&JsString>, b: Option<&str>) -> bool {
        match (a, b) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                a == b
                    || self.roots.renormalize_fingerprint(a)
                        == self.roots.renormalize_fingerprint(&b.into())
            }
            _ => false,
        }
    }

    /// `fingerprintOf`: a failure's stored fingerprint, else the one its errors describe.
    pub fn of(&self, result: &ResultRow) -> Option<JsString> {
        if result.outcome != Outcome::Fail {
            return None;
        }
        if let Some(fingerprint) = &result.fingerprint {
            return Some(fingerprint.into());
        }
        let errors: Vec<CheckError> = result.errors.iter().map(CheckError::from).collect();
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

pub(crate) fn result_row(c: &Cols<'_, '_, '_>) -> Result<ResultRow, StoreError> {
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
    select_results("", tail)
}

pub(crate) fn select_results(extra: &str, tail: &str) -> String {
    format!(
        "SELECT r.key, r.outcome, r.location_path, r.location_line, r.location_column,
           r.fingerprint, r.worktree_id, r.revision, r.commit_sha, r.run_id, r.recorded_at,
           f.errors AS errors, {extra}{CHECK_COLUMNS}
         FROM results r JOIN checks c ON c.id = r.check_id
         LEFT JOIN failure_texts f ON f.id = r.failure_id {tail}"
    )
}

const FOR_CHECK: &str =
    "WHERE c.project = ?1 AND c.test_path = ?2 AND c.kind = ?3 AND c.full_name = ?4";

/// `results.listForCheck(check, MAX_SAFE_INTEGER)`: newest first.
pub fn results_for_check(s: &Snapshot<'_>, check: &CheckId) -> Result<Vec<ResultRow>, StoreError> {
    let sql = results_sql(&format!(
        "{FOR_CHECK} ORDER BY r.recorded_at DESC, r.rowid DESC"
    ));
    let name = check.full_name.as_deref().unwrap_or("");
    let params = (&check.project, &check.test_path, check.kind.as_str(), name);
    query(s, &sql, params, result_row)
}

/// Only the saved key can have produced this failure. The two unique indexes on
/// check identity and (check_id, key) leave at most one row to decode.
pub(crate) fn failure_results(
    s: &Snapshot<'_>,
    check: &CheckId,
    key: Option<&String>,
) -> Result<Vec<ResultRow>, StoreError> {
    let Some(key) = key else {
        return Ok(Vec::new());
    };
    // Cols::text replaces invalid UTF-8. SQLite byte equality could miss a
    // match after that conversion, so retain the history read in this case.
    if key.contains(char::REPLACEMENT_CHARACTER) {
        return results_for_check(s, check);
    }
    let sql = results_sql(&format!("{FOR_CHECK} AND r.key = ?5"));
    let name = check.full_name.as_deref().unwrap_or("");
    let params = (
        &check.project,
        &check.test_path,
        check.kind.as_str(),
        name,
        key,
    );
    query(s, &sql, params, result_row)
}

/// `results.byKey(key, 0)`: no write.
pub fn results_by_key(s: &Snapshot<'_>, key: &str) -> Result<Vec<ResultRow>, StoreError> {
    let sql = results_sql("WHERE r.key = ?1 ORDER BY c.project, c.test_path, c.kind, c.full_name");
    query(s, &sql, [key], result_row)
}

fn source_location(l: &Location) -> SourceLocation {
    SourceLocation {
        path: (&l.path).into(),
        line: l.line,
        column: l.column,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Kind;

    #[test]
    fn rederive_only_missing_fingerprints_and_compare_before_text_encoding() {
        let rules = FingerprintRules {
            roots: TempRoots::new(&["/tmp"]),
            vt: VtPattern::Node24_21,
        };
        let error = squeal_json::parse(
            r#"{"name":"Error","message":"\ud800 9ms","location":{"path":"\udc00","line":3,"column":2}}"#,
        ).unwrap();
        let mut row = ResultRow {
            check: CheckId {
                kind: Kind::File,
                project: String::new(),
                test_path: "a.ts".into(),
                full_name: None,
            },
            key: "test".into(),
            outcome: Outcome::Fail,
            location: Some(Location {
                path: "fallback".into(),
                line: 1,
                column: 1,
            }),
            fingerprint: None,
            errors: vec![error],
            worktree_id: "a".into(),
            revision: 1,
            commit: None,
            run_id: "test".into(),
            recorded_at: 1,
        };
        let fresh = rules.of(&row).unwrap();
        assert_eq!(
            squeal_json::quote_js(&fresh),
            r#""Error: \ud800 <n>ms @ \udc00:3:2""#
        );
        assert!(!rules.same(Some(&fresh), Some("Error: � <n>ms @ �:3:2")));
        row.fingerprint = Some("Error: /tmp/run/test.ts @ 9ms:1:1".into());
        assert_eq!(rules.of(&row).unwrap(), "Error: /tmp/run/test.ts @ 9ms:1:1");
        assert!(rules.same(
            rules.of(&row).as_ref(),
            Some("Error: <tmp>/test.ts @ 9ms:1:1")
        ));
        row.outcome = Outcome::Pass;
        assert_eq!(rules.of(&row), None);
    }
}
