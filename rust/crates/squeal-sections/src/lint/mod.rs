//! The snapshot's `lint` block (`lintStatusOf`, `src/core/status/lint-status.ts`): spec 017 D8's
//! counts, reasons and progress, read from `lint.sqlite` with no daemon (`lintStatus`,
//! `src/core/lint/surface/report.ts`, `snapshot.ts`). Absent while `lint.enabled` is off.
//!
//! The lint store is opened read-only and never migrated (spec 032 D8). Where TypeScript opens
//! it (`openForReading`, `source.ts`): no file is the not-started block; a newer `user_version`
//! or a damaged file is the block with `unreadable`; any other failure loses the block
//! (`withLint`'s `failed`). An older `user_version`, which TypeScript migrates in place and then
//! reads, is the block with an `unreadable` of this port's own ([`older_store`]): a known gap until
//! cutover.

mod records;
mod rows;
mod status;

use std::path::Path;

use rusqlite::ErrorCode;
use squeal_code::Collation;
use squeal_code::since::{SinceScope, code_since};
use squeal_json::{Object, Value};
use squeal_store::repos::ShellSession;
use squeal_store::{ReadOptions, SCHEMA_VERSION, Snapshot, StoreError, StoreKind};

/// What `lintStatusOf` reads beyond the main store.
pub struct LintInputs<'a> {
    /// `lint.enabled` of the worktree's policy (row 032-11's).
    pub enabled: bool,
    /// `<common-dir>/squeal/lint.sqlite`.
    pub store: &'a Path,
    pub worktree_id: &'a str,
    /// The shell's session, which "since this session started" counts from.
    pub shell: &'a ShellSession,
    /// `localeCompare`'s collation, the default locale's.
    pub collation: &'a Collation,
    /// The moment a wait for CPU is judged fresh at: TypeScript reads `Date.now()` there.
    pub now_ms: f64,
}

/// `lintStatusOf`: `{ lint }`, or no field while the policy is off or the read failed. An error is
/// the main store's, which TypeScript does not catch either.
pub fn lint_status_of(main: &Snapshot<'_>, inputs: &LintInputs<'_>) -> Result<Object, StoreError> {
    let mut out = Object::new();
    if !inputs.enabled {
        return Ok(out);
    }
    let since = code_since(main, inputs.worktree_id, inputs.shell)?;
    let scope = match since.as_ref().map(|s| s.scope) {
        Some(SinceScope::Session) => Value::from("session"),
        Some(SinceScope::Oldest) => Value::from("oldest"),
        None => Value::Null,
    };
    // One attempt, as `openForReading` opens it: a store locked past the busy timeout leaves the
    // section out (review wave 2d B2).
    let read = squeal_store::read_with(inputs.store, StoreKind::Lint, ReadOptions::ONCE, |lint| {
        status::read(
            lint,
            inputs,
            since.as_ref().map(|s| &s.bound),
            scope.clone(),
        )
    });
    let closed = |unreadable: Option<String>| closed(scope.clone(), unreadable);
    let lint = match read {
        Ok(block) => Some(block),
        Err(StoreError::Missing { .. }) => Some(closed(None)),
        Err(StoreError::Version { found, .. }) if found > SCHEMA_VERSION => Some(closed(Some(
            format!("a newer Squeal made it (schema {found}; this one reads {SCHEMA_VERSION})"),
        ))),
        Err(StoreError::Version { found, .. }) => Some(closed(Some(older_store(found)))),
        Err(StoreError::Sqlite { source, .. }) => damaged(&source).map(|why| closed(Some(why))),
        Err(_) => None,
    };
    if let Some(lint) = lint {
        out.insert("lint", lint);
    }
    Ok(out)
}

/// The `unreadable` reason of a store an older Squeal made, which TypeScript would migrate.
pub fn older_store(found: i64) -> String {
    format!(
        "an older Squeal made it (schema {found}; this one reads {SCHEMA_VERSION}); a daemon start migrates it"
    )
}

/// `unreadableOf`'s `corrupt`: `the file is damaged (<String(error)>)`, for SQLite's corrupt and
/// not-a-database codes (`isCorruption`); `None` for any other error.
fn damaged(source: &rusqlite::Error) -> Option<String> {
    let rusqlite::Error::SqliteFailure(failure, message) = source else {
        return None;
    };
    if !matches!(
        failure.code,
        ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase
    ) {
        return None;
    }
    let text = message.clone().unwrap_or_else(|| failure.to_string());
    Some(format!("the file is damaged (Error: {text})"))
}

/// `closedAs`'s empty block: nothing counted, `unreadable` when given, else `linting` 0 of 0.
fn closed(since: Value, unreadable: Option<String>) -> Value {
    let mut block = Object::new();
    block.insert("v", 1i64);
    block.insert("files", 0i64);
    block.insert("failing", 0i64);
    block.insert("sinceRegistration", 0i64);
    block.insert("since", since);
    block.insert("pending", 0i64);
    block.insert("stale", 0i64);
    block.insert("unknown", 0i64);
    block.insert("reasons", Value::Array(Vec::new()));
    match unreadable {
        Some(why) => block.insert("unreadable", why),
        None => block.insert(
            "linting",
            squeal_json::object! { "done" => 0i64, "total" => 0i64 },
        ),
    }
    Value::Object(block)
}
