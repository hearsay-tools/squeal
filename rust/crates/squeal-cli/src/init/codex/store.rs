//! The fixed plugin's runtime store in its data directory (`src/harness/codex/adapter/{layout,
//! store,publish,selection}.ts`, spec 002 D8 and D9): read-only readiness for setup, and the
//! selection a new session makes, which retains the seed and advances `runtime/current.json`
//! under the adapter's own SQLite selection lock.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use squeal_json::Value;

use super::manifest::{RuntimeError, check_root};
use super::paths::{is_newer, is_version};
use super::publish::{publish, set_mode, unwritable};

pub(super) fn runtime_root(data: &Path, version: &str) -> PathBuf {
    data.join("versions").join(version)
}

fn current_file(data: &Path) -> PathBuf {
    data.join("runtime").join("current.json")
}

/// `current.json`: `Ok(None)` when absent, `Err(())` when it is no current record.
pub(super) fn read_current(data: &Path) -> Result<Option<String>, ()> {
    let text = match fs::read_to_string(current_file(data)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(()),
    };
    let value = squeal_json::parse(&text).map_err(|_| ())?;
    let schema = matches!(value.get("schema"), Some(Value::Int(1)))
        || matches!(value.get("schema"), Some(Value::Real(x)) if *x == 1.0);
    match value.get("version").and_then(Value::as_str) {
        Some(version) if schema && value.as_object().is_some() && is_version(version) => {
            Ok(Some(version.to_owned()))
        }
        _ => Err(()),
    }
}

/// One runtime's readiness: its version, and what is wrong when it is not ready.
pub(super) struct RuntimeState {
    pub(super) version: Option<String>,
    pub(super) problem: Option<String>,
}

impl RuntimeState {
    pub(super) fn ready(&self) -> bool {
        self.problem.is_none()
    }
}

pub(super) struct Readiness {
    pub(super) adapter_version: Option<String>,
    pub(super) current: RuntimeState,
    pub(super) seed: RuntimeState,
}

impl Readiness {
    /// A new session can select a runtime: the current one or the seed.
    pub(super) fn ready(&self) -> bool {
        self.current.ready() || self.seed.ready()
    }

    /// The runtime a new session selects now: the current one unless the seed is newer.
    pub(super) fn selected(&self) -> Option<String> {
        let current = self
            .current
            .version
            .as_ref()
            .filter(|_| self.current.ready());
        let seed = self.seed.version.as_ref().filter(|_| self.seed.ready());
        match (current, seed) {
            (Some(c), s) if s.is_none_or(|s| !is_newer(s, c)) => Some(c.clone()),
            (c, s) => s.or(c).cloned(),
        }
    }
}

fn state(root: &Path, expected: Option<&str>, node: Option<&str>) -> RuntimeState {
    match check_root(root, expected, node) {
        Ok(manifest) => RuntimeState {
            version: Some(manifest.version),
            problem: None,
        },
        Err(error) => RuntimeState {
            version: expected.map(str::to_owned),
            problem: Some(error.message),
        },
    }
}

/// Read-only readiness of the adapter's runtimes (`runtimeReadiness`).
pub(super) fn readiness(plugin_root: &Path, data: &Path, node: Option<&str>) -> Readiness {
    let current = match read_current(data) {
        Ok(None) => RuntimeState {
            version: None,
            problem: Some("no runtime is selected".to_owned()),
        },
        Err(()) => RuntimeState {
            version: None,
            problem: Some(format!("{} is unreadable", current_file(data).display())),
        },
        Ok(Some(version)) => state(&runtime_root(data, &version), Some(version.as_str()), node),
    };
    let seed = state(&plugin_root.join("seed"), None, node);
    let adapter_version = fs::read_to_string(plugin_root.join(".codex-plugin").join("plugin.json"))
        .ok()
        .and_then(|t| squeal_json::parse(&t).ok())
        .and_then(|v| v.get("version").and_then(Value::as_str).map(str::to_owned));
    Readiness {
        adapter_version,
        current,
        seed,
    }
}

/// The runtime update's state file, `runtime/update.json`, when it is a valid record.
pub(super) fn read_update_state(data: &Path) -> Option<Value> {
    let text = fs::read_to_string(data.join("runtime").join("update.json")).ok()?;
    let value = squeal_json::parse(&text).ok()?;
    let schema = matches!(value.get("schema"), Some(Value::Int(1)))
        || matches!(value.get("schema"), Some(Value::Real(x)) if *x == 1.0);
    let valid = schema
        && value.get("checkedAt").and_then(Value::as_str).is_some()
        && value.get("nextCheckAt").and_then(Value::as_str).is_some()
        && matches!(
            value.get("outcome").and_then(Value::as_str),
            Some("updated" | "current" | "failed")
        );
    valid.then_some(value)
}

/// A selected runtime: its retained root, version and where it came from.
#[derive(Debug)]
pub(super) struct Selected {
    pub(super) root: PathBuf,
    pub(super) version: String,
    pub(super) source: &'static str,
}

/// The runtime a new session selects (`selectRuntime` without a session, `chooseNew`): the
/// current one, or the seed when no current one is usable or the seed is newer, retaining the
/// seed when it is not yet retained and advancing `current.json`.
pub(super) fn select_new(
    plugin_root: &Path,
    data: &Path,
    node: Option<&str>,
) -> Result<Selected, RuntimeError> {
    let now = match read_current(data) {
        Ok(None) => Err("none".to_owned()),
        Err(()) => Err(format!("{} is unreadable", current_file(data).display())),
        Ok(Some(version)) => {
            let root = runtime_root(data, &version);
            check_root(&root, Some(version.as_str()), node)
                .map(|_| (root, version))
                .map_err(|e| e.message)
        }
    };
    let seed_root = plugin_root.join("seed");
    let seed = match check_root(&seed_root, None, node) {
        Ok(manifest) => manifest.version,
        Err(error) => {
            return match now {
                Ok((root, version)) => Ok(Selected {
                    root,
                    version,
                    source: "current",
                }),
                Err(problem) => Err(RuntimeError::new(
                    "no-runtime",
                    format!(
                        "No usable Squeal runtime. Installed: {problem}. The plugin's seed: {}. Reinstall the Squeal plugin (codex plugin add squeal@hearsay) or run Squeal's install.sh.",
                        error.message
                    ),
                )),
            };
        }
    };
    if let Ok((root, version)) = &now
        && !is_newer(&seed, version)
    {
        return Ok(Selected {
            root: root.clone(),
            version: version.clone(),
            source: "current",
        });
    }
    if check_root(&runtime_root(data, &seed), Some(seed.as_str()), node).is_err() {
        publish(&seed_root, data, node)?;
    }
    let (root, version) = select_current(data, &seed, node, || Ok(()))?;
    let source = if version == seed { "seed" } else { "current" };
    Ok(Selected {
        root,
        version,
        source,
    })
}

/// Selects monotonically under the selection lock and returns the usable winner
/// (`selectCurrent`).
pub(super) fn select_current(
    data: &Path,
    version: &str,
    node: Option<&str>,
    before_select: impl FnOnce() -> Result<(), RuntimeError>,
) -> Result<(PathBuf, String), RuntimeError> {
    let lock = acquire_selection(data)?;
    let result = select_locked(data, version, node, before_select);
    drop(lock);
    result
}

/// `selectCurrent`'s work while the selection lock is held.
fn select_locked(
    data: &Path,
    version: &str,
    node: Option<&str>,
    before_select: impl FnOnce() -> Result<(), RuntimeError>,
) -> Result<(PathBuf, String), RuntimeError> {
    let candidate = runtime_root(data, version);
    check_root(&candidate, Some(version), node)?;
    let current = read_current(data);
    let advance = match &current {
        Ok(Some(current)) => is_newer(version, current),
        _ => true,
    };
    before_select()?;
    if advance {
        write_atomic(
            &current_file(data),
            &format!(
                "{{\"schema\":1,\"version\":{}}}\n",
                squeal_json::quote(version)
            ),
        )
        .map_err(|e| unwritable(data, &e))?;
    } else if let Ok(Some(current)) = current {
        let root = runtime_root(data, &current);
        // Preserve the newer record, but allow the seed fallback if its tree is gone.
        if check_root(&root, Some(current.as_str()), node).is_ok() {
            return Ok((root, current));
        }
    }
    Ok((candidate, version.to_owned()))
}

/// A nonblocking exclusive transaction on `runtime/current.json.sqlite`, the lock the adapter's
/// hooks take; separate from the updater's download lock.
fn acquire_selection(data: &Path) -> Result<rusqlite::Connection, RuntimeError> {
    let file = data.join("runtime").join("current.json.sqlite");
    let db = fs::create_dir_all(data.join("runtime"))
        .map_err(|e| unwritable(data, &e))
        .and_then(|()| rusqlite::Connection::open(&file).map_err(|e| unwritable(data, &e)))?;
    db.execute_batch("PRAGMA busy_timeout = 0")
        .map_err(|e| unwritable(data, &e))?;
    if let Err(error) = db.execute_batch("BEGIN EXCLUSIVE") {
        if error.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy) {
            return Err(RuntimeError::new(
                "selection-busy",
                format!(
                    "Squeal runtime selection under {} is busy. Retry this hook or command; no session runtime was changed.",
                    data.display()
                ),
            ));
        }
        return Err(unwritable(data, &error));
    }
    Ok(db)
}

/// Replaces `path` with `text` whole: written beside it, then renamed over it.
pub(super) fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}.{ms}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp);
    let _ = fs::remove_file(&tmp);
    let result = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .and_then(|()| set_mode(&tmp, 0o644))
        .and_then(|()| fs::rename(&tmp, path));
    let _ = fs::remove_file(&tmp);
    result
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
