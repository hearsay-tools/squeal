//! `readStatus(cwd, ...)` around the snapshot (`withStatusStore` in `src/core/status/open.ts`):
//! the worktree and its store, the busy retry (`CLI_READ_RETRY_MS`), each way the store gives no
//! answer as `StatusUnavailable`, and `withConfigProblems`.

use std::path::Path;

use squeal_json::{JsString, Object, Value};
use squeal_policy::LoadedPolicy;
use squeal_policy::status::{config_problems, ignored_config};
use squeal_presence::host::HostEnv;
use squeal_store::layout::{StorePaths, find_worktree_root, resolve_common_dir};
use squeal_store::{SCHEMA_VERSION, StoreError, StoreKind};

use crate::snapshot::{Reads, snapshot};
use crate::{Request, Source, Thrown};

/// `StatusUnavailable`'s `reason` and `message`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unavailable {
    pub reason: &'static str,
    /// JavaScript text: a thrown error's message may hold a lone surrogate (V8 quotes one code
    /// unit of a JSON token), which `JSON.stringify` writes as an escape.
    pub message: JsString,
}

impl Unavailable {
    fn of(reason: &'static str, detail: impl Into<JsString>) -> Self {
        Self {
            reason,
            message: concat("status unavailable, ", &detail.into()),
        }
    }

    /// `{ schemaVersion, available: false, reason, message }`.
    pub fn to_object(&self) -> Object {
        let mut o = Object::new();
        o.insert("schemaVersion", 1i64);
        o.insert("available", false);
        o.insert("reason", self.reason);
        o.insert("message", self.message.clone());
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
        error => thrown(&js_text(error)),
    }
}

/// `store unreadable: ${String(error)}`: what `readOnce` catches.
fn thrown(text: &JsString) -> Unavailable {
    Unavailable::of("store-unreadable", concat("store unreadable: ", text))
}

/// `prefix + rest`, as a template literal joins them: no code unit of `rest` is replaced.
fn concat(prefix: &str, rest: &JsString) -> JsString {
    let mut out = JsString::from(prefix);
    out.push_js(rest);
    out
}

/// `String(error)` of what TypeScript throws where the read met `error` (review wave 2d B1;
/// `NOTES.md`, "Thrown errors"): `JSON.parse`'s `SyntaxError`, `codec.ts`'s `TypeError`, and
/// `node:sqlite`'s `Error` with SQLite's message. The V8 message stays a [`JsString`].
fn js_text(error: &StoreError) -> JsString {
    match error {
        StoreError::Json { text, .. } => {
            let units: Vec<u16> = text.encode_utf16().collect();
            let message = squeal_policy::json_parse_error(&units).unwrap_or_default();
            concat("SyntaxError: ", &message)
        }
        StoreError::Decode { column, reason, .. } => {
            format!("TypeError: squeal store: {column} {reason}").into()
        }
        StoreError::MissingTable { table, .. } => format!("Error: no such table: {table}").into(),
        // `sqlite3_errmsg`, as `node:sqlite` throws it: never rusqlite's display, which adds the
        // SQL and offset to a prepare error.
        StoreError::Sqlite { source, .. } => match error.sqlite_message() {
            Some(message) => format!("Error: {message}").into(),
            None => format!("Error: {source}").into(),
        },
        other => format!("Error: {other}").into(),
    }
}

/// `String(error)` of the error Node's `fs` throws: `Error: <CODE>: <message>, <syscall>`, with
/// the path after `open`. The call and path ride in a [`squeal_presence::FsCall`]; an error
/// without one (`worktreeIdFor`'s `realpathSync`, only when the root goes away mid-command) is
/// worded without them.
fn fs_text(error: &std::io::Error) -> JsString {
    match error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<squeal_presence::FsCall>())
    {
        Some(call) => squeal_policy::node_error(&call.source, call.syscall, &call.path).into(),
        None => squeal_policy::node_error(error, "lstat", Path::new("")).into(),
    }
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
    read_from(request, owned, Source::Live(&crate::Daemon::default()))
}
pub(super) fn read_from(
    request: &Request<'_>,
    owned: &ReadsOwned<'_>,
    source: Source<'_>,
) -> Object {
    let root = find_worktree_root(request.cwd);
    let common = root
        .as_deref()
        .and_then(|root| resolve_common_dir(root).ok().flatten());
    let (Some(root), Some(common)) = (root.clone(), common) else {
        return with_config_problems(outside(request.cwd), root.as_deref(), owned);
    };
    let paths = match source {
        Source::Scratch(p, _) if p.dir == common.join("squeal-dev") && request.cwd == root => p,
        Source::Scratch(..) => return outside(request.cwd).to_object(),
        Source::Live(_) => &StorePaths::of(&common),
    };
    let host_env = HostEnv::from_env(request.env, request.home_dir);
    let read = crate::timing::read(&paths.store, StoreKind::Main, |s| {
        snapshot(
            s,
            &owned.reads(&root, &common, &host_env, request.uid),
            source,
        )
    });
    let failed = match read {
        // The retry loop has ended and the connection is closed. Never probe under the read.
        Ok(Ok(snapshot)) => match snapshot.finish(request) {
            Ok(fields) => return fields,
            Err(error) => thrown(&format!("Error: Node pin registration: {error}").into()),
        },
        Ok(Err(Thrown::Io(error))) => thrown(&fs_text(&error)),
        Ok(Err(Thrown::Policy(error))) => thrown(&concat("Error: ", &error)),
        Err(error) => unavailable_of(&error, paths),
    };
    with_config_problems(failed, Some(&root), owned)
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
    pub imports: crate::ImportsDetail,
}

impl ReadsOwned<'_> {
    fn reads<'b>(
        &'b self,
        root: &'b Path,
        common_dir: &'b Path,
        host_env: &'b HostEnv,
        uid: u32,
    ) -> Reads<'b> {
        Reads {
            root,
            common_dir,
            host_env,
            uid,
            now: self.now,
            wall_ms: self.wall_ms,
            shell: self.shell,
            collation: self.collation,
            policies: self.policies,
            fingerprint: self.fingerprint,
            version: self.version,
            imports: self.imports,
        }
    }
}

/// `withConfigProblems(result, cwd)`: outside a worktree, nothing more.
fn with_config_problems(
    failed: Unavailable,
    root: Option<&Path>,
    owned: &ReadsOwned<'_>,
) -> Object {
    let mut o = failed.to_object();
    let Some(root) = root else {
        return o;
    };
    let policy = owned.policies.of(root);
    if let Some(problems) = config_problems(&policy.loaded) {
        if let Some(fallback) = policy.loaded.fallback() {
            o.insert("configFallback", fallback);
        }
        o.insert(
            "configProblems",
            Value::Array(problems.iter().cloned().map(Value::from).collect()),
        );
    }
    insert_ignored(&mut o, &policy.loaded, None, owned.version);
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

#[cfg(test)]
mod tests {
    use std::io;
    use std::path::PathBuf;

    use squeal_presence::FsCall;

    use super::*;

    fn store() -> PathBuf {
        PathBuf::from("/r/.git/squeal/store.sqlite")
    }

    #[test]
    fn words_a_store_error_as_typescript_throws_it() {
        let json = StoreError::Json {
            store: store(),
            column: "test_files".into(),
            text: "not JSON".into(),
        };
        assert_eq!(
            js_text(&json),
            r#"SyntaxError: Unexpected token 'o', "not JSON" is not valid JSON"#
        );
        // V8 quotes one code unit of the token: half of the emoji, a lone surrogate.
        let emoji = StoreError::Json {
            store: store(),
            column: "test_files".into(),
            text: "\u{1f4a5}".into(),
        };
        let mut want: Vec<u16> = "SyntaxError: Unexpected token '".encode_utf16().collect();
        want.push(0xd83d);
        want.extend("', \"\u{1f4a5}\" is not valid JSON".encode_utf16());
        assert_eq!(js_text(&emoji), JsString::from_utf16(want));
        let decode = StoreError::Decode {
            store: store(),
            column: "trigger".into(),
            reason: "has unexpected value bogus".into(),
        };
        assert_eq!(
            js_text(&decode),
            "TypeError: squeal store: trigger has unexpected value bogus"
        );
        let table = StoreError::MissingTable {
            store: store(),
            table: "runs".into(),
        };
        assert_eq!(js_text(&table), "Error: no such table: runs");
    }

    #[test]
    fn words_a_file_error_with_its_call_and_path() {
        let call = FsCall {
            syscall: "open",
            path: PathBuf::from("/r/.git/HEAD"),
            source: io::Error::from_raw_os_error(13),
        };
        let error = io::Error::new(io::ErrorKind::PermissionDenied, call);
        assert_eq!(
            fs_text(&error),
            "Error: EACCES: permission denied, open '/r/.git/HEAD'"
        );
        assert_eq!(
            fs_text(&io::Error::from_raw_os_error(13)),
            "Error: EACCES: permission denied, lstat"
        );
    }
}
