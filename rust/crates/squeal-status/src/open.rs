//! `readStatus(cwd, ...)` around the snapshot (`withStatusStore` in `src/core/status/open.ts`):
//! the worktree and its store, the busy retry (`CLI_READ_RETRY_MS`), each way the store gives no
//! answer as `StatusUnavailable`, and `withConfigProblems`.

use std::path::Path;

use squeal_json::{Object, Value};
use squeal_policy::status::{config_problems, ignored_config};
use squeal_policy::{LoadedPolicy, load_policy};
use squeal_store::layout::{StorePaths, find_worktree_root, resolve_common_dir};
use squeal_store::{SCHEMA_VERSION, StoreError, StoreKind};

use crate::snapshot::{Reads, snapshot};
use crate::{Request, Thrown};

/// `StatusUnavailable`'s `reason` and `message`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unavailable {
    pub reason: &'static str,
    pub message: String,
}

impl Unavailable {
    fn of(reason: &'static str, detail: String) -> Self {
        Self {
            reason,
            message: format!("status unavailable, {detail}"),
        }
    }

    /// `{ schemaVersion, available: false, reason, message }`.
    pub fn to_object(&self) -> Object {
        let mut o = Object::new();
        o.insert("schemaVersion", 1i64);
        o.insert("available", false);
        o.insert("reason", self.reason);
        o.insert("message", self.message.as_str());
        o
    }
}

/// `${cwd} is not inside a git worktree`.
pub fn outside(cwd: &Path) -> Unavailable {
    Unavailable::of(
        "no-store",
        format!("{} is not inside a git worktree", cwd.display()),
    )
}

/// What `readOnce` and `withStatusStore` say for a read of the main store that failed.
pub fn unavailable_of(error: &StoreError, paths: &StorePaths) -> Unavailable {
    match error {
        StoreError::Missing { store } => Unavailable::of(
            "no-store",
            format!("no Squeal store at {}", store.display()),
        ),
        StoreError::Version { found, .. } if *found > SCHEMA_VERSION => Unavailable::of(
            "store-newer",
            format!(
                "store version newer than this Squeal (store {found}, supported {SCHEMA_VERSION})"
            ),
        ),
        StoreError::Version { found, .. } => Unavailable::of(
            "store-unreadable",
            format!(
                "store schema {found} is older than supported {SCHEMA_VERSION}; start a daemon to migrate it"
            ),
        ),
        StoreError::Busy { waited, .. } => Unavailable::of(
            "timeout",
            format!(
                "store busy, waited {} ms: another process holds the store's lock; run the command again once it is released",
                waited.as_millis()
            ),
        ),
        error if is_corruption(error) => Unavailable::of(
            "store-unreadable",
            format!("store at {} is corrupt", paths.store.display()),
        ),
        error => thrown(&error.to_string()),
    }
}

/// `store unreadable: ${String(error)}`: what `readOnce` catches.
fn thrown(text: &str) -> Unavailable {
    Unavailable::of("store-unreadable", format!("store unreadable: {text}"))
}

/// SQLITE_CORRUPT or SQLITE_NOTADB (`isCorruption`).
fn is_corruption(error: &StoreError) -> bool {
    let StoreError::Sqlite { source, .. } = error else {
        return false;
    };
    source
        .sqlite_error()
        .is_some_and(|failure| matches!(failure.extended_code.get() & 0xff, 11 | 26))
}

/// `readStatus` then `withConfigProblems`: the snapshot, or the unavailable result with the
/// worktree's config problems and ignored keys.
pub fn read_status(request: &Request<'_>, owned: &ReadsOwned<'_>) -> Object {
    let root = find_worktree_root(request.cwd);
    let common = root
        .as_deref()
        .and_then(|root| resolve_common_dir(root).ok().flatten());
    let (Some(root), Some(common)) = (root.clone(), common) else {
        return with_config_problems(outside(request.cwd), root.as_deref(), request.version);
    };
    let paths = StorePaths::of(&common);
    let read = squeal_store::read(&paths.store, StoreKind::Main, |s| {
        snapshot(s, &owned.reads(&root, &common))
    });
    let failed = match read {
        Ok(Ok(snapshot)) => return snapshot,
        Ok(Err(Thrown::Io(error))) => thrown(&format!("Error: {error}")),
        Ok(Err(Thrown::Policy(error))) => thrown(&format!("Error: {error}")),
        Err(error) => unavailable_of(&error, &paths),
    };
    with_config_problems(failed, Some(&root), request.version)
}

/// What a read owns beside its paths, for [`Reads`].
pub struct ReadsOwned<'a> {
    pub now: f64,
    pub wall_ms: f64,
    pub shell: &'a squeal_store::repos::ShellSession,
    pub collation: &'a squeal_code::Collation,
    pub policies: &'a crate::policy::Policies,
    pub fingerprint: &'a squeal_states::FingerprintRules,
    pub version: &'a str,
}

impl ReadsOwned<'_> {
    fn reads<'b>(&'b self, root: &'b Path, common_dir: &'b Path) -> Reads<'b> {
        Reads {
            root,
            common_dir,
            now: self.now,
            wall_ms: self.wall_ms,
            shell: self.shell,
            collation: self.collation,
            policies: self.policies,
            fingerprint: self.fingerprint,
            version: self.version,
        }
    }
}

/// `withConfigProblems(result, cwd)`: outside a worktree, nothing more.
fn with_config_problems(failed: Unavailable, root: Option<&Path>, version: &str) -> Object {
    let mut o = failed.to_object();
    let Some(root) = root else {
        return o;
    };
    let loaded = load_policy(root);
    if let Some(problems) = config_problems(&loaded) {
        o.insert(
            "configProblems",
            Value::Array(problems.iter().cloned().map(Value::from).collect()),
        );
    }
    insert_ignored(&mut o, &loaded, None, version);
    o
}

/// `...ignoredConfigOf(root, daemon)`.
pub fn insert_ignored(o: &mut Object, loaded: &LoadedPolicy, daemon: Option<&str>, own: &str) {
    let rules = ignored_config(loaded, daemon, own);
    if !rules.is_empty() {
        let rules = rules.iter().map(|rule| rule.to_value()).collect();
        o.insert("ignoredConfig", Value::Array(rules));
    }
}
