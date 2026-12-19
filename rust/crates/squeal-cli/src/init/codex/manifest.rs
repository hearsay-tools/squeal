//! A runtime root's identity, `runtime.json` (`src/harness/codex/adapter/manifest.ts`, spec 002
//! D9): the hook check (`check_root`) and publication's whole-tree check (`verify_tree`).

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use squeal_json::{Object, Value};

use super::paths;

pub(super) const RUNTIME_MANIFEST: &str = "runtime.json";
pub(super) const PLUGIN_MANIFEST: &str = ".codex-plugin/plugin.json";
const LAUNCHER: &str = "bin/squeal-launcher";

/// What every runtime root holds besides `runtime.json`.
const REQUIRED_ENTRIES: [&str; 15] = [
    PLUGIN_MANIFEST,
    "dist/runtime.mjs",
    "dist/cli/squeal.mjs",
    "dist/session-start.mjs",
    "dist/user-prompt-submit.mjs",
    "dist/pre-tool-use.mjs",
    "dist/post-tool-use.mjs",
    "dist/stop.mjs",
    "dist/stop-slow.mjs",
    "dist/subagent-start.mjs",
    "dist/subagent-stop.mjs",
    "dist/interrupt.mjs",
    "dist/session-end.mjs",
    "skills/squeal/SKILL.md",
    LAUNCHER,
];

/// A runtime that cannot be published or selected, with what to do about it.
#[derive(Debug)]
pub(super) struct RuntimeError {
    pub(super) kind: &'static str,
    pub(super) transient: bool,
    pub(super) message: String,
}

impl RuntimeError {
    pub(super) fn new(kind: &'static str, message: String) -> Self {
        let transient = matches!(
            kind,
            "network" | "timeout" | "staging" | "selection-busy" | "unwritable-data"
        );
        Self {
            kind,
            transient,
            message,
        }
    }
}

fn invalid(root: &Path, detail: &str) -> RuntimeError {
    RuntimeError::new(
        "invalid-runtime",
        format!("{} is no valid Squeal runtime: {detail}", root.display()),
    )
}

pub(super) struct Manifest {
    pub(super) version: String,
    pub(super) node_floor: String,
    /// Path, SHA-256 and mode, in `runtime.json`'s order.
    pub(super) files: Vec<(String, String, i64)>,
}

impl Manifest {
    pub(super) fn entry(&self, path: &str) -> Option<&(String, String, i64)> {
        self.files.iter().find(|(p, _, _)| p == path)
    }
}

/// The Node version the plugin's hooks run, `node --version` on `PATH` without its `v`; `None`
/// without one. TypeScript reads its own `process.versions.node` (D15, `NOTES.md`).
pub(super) fn node_version() -> Option<&'static str> {
    static NODE: OnceLock<Option<String>> = OnceLock::new();
    NODE.get_or_init(|| {
        let out = Command::new("node").arg("--version").output().ok()?;
        let text = String::from_utf8(out.stdout).ok()?;
        let version = text.trim().trim_start_matches('v').to_owned();
        (out.status.success() && !version.is_empty()).then_some(version)
    })
    .as_deref()
}

/// Whether Node `node` is at least `floor`.
pub(super) fn meets_floor(node: &str, floor: &str) -> bool {
    let number = |s: Option<&str>| s.map_or(0.0, |p| p.parse::<f64>().unwrap_or(f64::NAN));
    let mut have = node.split('.');
    let mut need = floor.split('.');
    for _ in 0..3 {
        let (a, b) = (number(have.next()), number(need.next()));
        // `NaN !== NaN`, and `NaN > b` is false, as in TypeScript.
        if a != b || a.is_nan() {
            return a > b;
        }
    }
    true
}

fn is_inventory_path(path: &str) -> bool {
    if path == RUNTIME_MANIFEST || path.contains('\\') || path.starts_with('/') {
        return false;
    }
    path.split('/')
        .all(|s| !s.is_empty() && s != "." && s != "..")
}

fn is_sha256(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A JavaScript number equal to `n`.
pub(super) fn is_number(value: &Value, n: i64) -> bool {
    match value {
        Value::Int(x) => *x == n,
        #[allow(clippy::cast_precision_loss)]
        Value::Real(x) => *x == n as f64,
        _ => false,
    }
}

/// Parses `runtime.json` text of `root`; `invalid-runtime` for any other shape.
pub(super) fn parse_manifest(root: &Path, text: &str) -> Result<Manifest, RuntimeError> {
    let value = squeal_json::parse(text)
        .map_err(|_| invalid(root, &format!("{RUNTIME_MANIFEST} is not JSON")))?;
    let Some(object) = value
        .as_object()
        .filter(|o| o.get("schema").is_some_and(|s| is_number(s, 1)))
    else {
        return Err(invalid(
            root,
            &format!("{RUNTIME_MANIFEST} has no supported schema"),
        ));
    };
    let version = object
        .get("version")
        .and_then(Value::as_str)
        .filter(|v| paths::is_version(v))
        .ok_or_else(|| invalid(root, &format!("{RUNTIME_MANIFEST} names no plain version")))?;
    let node_floor = object
        .get("nodeFloor")
        .and_then(Value::as_str)
        .filter(|v| paths::is_version(v))
        .ok_or_else(|| {
            invalid(
                root,
                &format!("{RUNTIME_MANIFEST} names no supported Node floor"),
            )
        })?;
    let inventory = object
        .get("files")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid(root, &format!("{RUNTIME_MANIFEST} has no file inventory")))?;
    let mut files = Vec::with_capacity(inventory.len());
    for (path, entry) in inventory.iter() {
        let path = path.to_string_lossy().into_owned();
        if !is_inventory_path(&path) {
            return Err(invalid(
                root,
                &format!("unsafe inventory path {}", squeal_json::quote(&path)),
            ));
        }
        let sha = entry
            .get("sha256")
            .and_then(Value::as_str)
            .filter(|s| is_sha256(s))
            .ok_or_else(|| invalid(root, &format!("{path} has no SHA-256")))?;
        let mode = match entry.get("mode") {
            Some(m) if is_number(m, 0o644) => 0o644,
            Some(m) if is_number(m, 0o755) => 0o755,
            _ => {
                return Err(invalid(
                    root,
                    &format!("{path} has a mode other than 0644 or 0755"),
                ));
            }
        };
        files.push((path, sha.to_owned(), mode));
    }
    let manifest = Manifest {
        version: version.to_owned(),
        node_floor: node_floor.to_owned(),
        files,
    };
    for required in REQUIRED_ENTRIES {
        if manifest.entry(required).is_none() {
            return Err(invalid(root, &format!("{required} is missing")));
        }
    }
    if manifest.entry(LAUNCHER).is_none_or(|e| e.2 != 0o755) {
        return Err(invalid(root, &format!("{LAUNCHER} must have mode 0755")));
    }
    // One spelling, which also refuses duplicate keys (row 002-30).
    if serialize(&manifest) != text {
        return Err(invalid(
            root,
            &format!("{RUNTIME_MANIFEST} is not in its canonical form"),
        ));
    }
    Ok(manifest)
}

/// `runtime.json`'s one spelling: `schema`, `version`, `nodeFloor`, `files` sorted by path.
fn serialize(manifest: &Manifest) -> String {
    let mut sorted: Vec<&(String, String, i64)> = manifest.files.iter().collect();
    sorted.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    let mut files = Object::new();
    for (path, sha, mode) in sorted {
        let mut entry = Object::new();
        entry.insert("sha256", sha.as_str());
        entry.insert("mode", *mode);
        files.insert(path.as_str(), Value::Object(entry));
    }
    let mut out = Object::new();
    out.insert("schema", 1_i64);
    out.insert("version", manifest.version.as_str());
    out.insert("nodeFloor", manifest.node_floor.as_str());
    out.insert("files", Value::Object(files));
    format!("{}\n", squeal_json::to_string_pretty(&Value::Object(out)))
}

/// The version `root`'s plugin manifest names, after checking it is Squeal's.
fn plugin_version(root: &Path) -> Result<String, RuntimeError> {
    let value = fs::read_to_string(root.join(PLUGIN_MANIFEST))
        .ok()
        .and_then(|t| squeal_json::parse(&t).ok())
        .ok_or_else(|| invalid(root, &format!("{PLUGIN_MANIFEST} is missing or not JSON")))?;
    match (
        value.get("name").and_then(Value::as_str),
        value.get("version").and_then(Value::as_str),
    ) {
        (Some("squeal"), Some(version)) => Ok(version.to_owned()),
        _ => Err(invalid(
            root,
            &format!("{PLUGIN_MANIFEST} does not name squeal and a version"),
        )),
    }
}

/// `runtime.json` of `root`, read and parsed, with its text.
pub(super) fn read_manifest(root: &Path) -> Result<(Manifest, String), RuntimeError> {
    let text = fs::read_to_string(root.join(RUNTIME_MANIFEST))
        .map_err(|_| invalid(root, &format!("{RUNTIME_MANIFEST} is missing")))?;
    Ok((parse_manifest(root, &text)?, text))
}

/// A hook's check of `root`: both manifests name `expected` (or agree), Node meets the floor,
/// and every required entry is a regular file. Reads no bundle bytes.
pub(super) fn check_root(
    root: &Path,
    expected: Option<&str>,
    node: Option<&str>,
) -> Result<Manifest, RuntimeError> {
    let (manifest, _) = read_manifest(root)?;
    let named = plugin_version(root)?;
    if named != manifest.version {
        return Err(invalid(
            root,
            &format!(
                "{PLUGIN_MANIFEST} names {named}, {RUNTIME_MANIFEST} {}",
                manifest.version
            ),
        ));
    }
    if let Some(expected) = expected
        && manifest.version != expected
    {
        return Err(invalid(
            root,
            &format!("it holds runtime {}, not {expected}", manifest.version),
        ));
    }
    let floor = &manifest.node_floor;
    match node {
        Some(node) if meets_floor(node, floor) => {}
        Some(node) => {
            return Err(RuntimeError::new(
                "unsupported-node",
                format!(
                    "Squeal runtime {} needs Node {floor} or later; this hook runs Node {node}.",
                    manifest.version
                ),
            ));
        }
        None => {
            return Err(RuntimeError::new(
                "unsupported-node",
                format!(
                    "Squeal runtime {} needs Node {floor} or later; no node is on PATH.",
                    manifest.version
                ),
            ));
        }
    }
    for entry in REQUIRED_ENTRIES {
        if !fs::symlink_metadata(root.join(entry)).is_ok_and(|m| m.is_file()) {
            return Err(invalid(root, &format!("{entry} is missing")));
        }
    }
    Ok(manifest)
}

/// Every regular file under `root` by relative `/` path, sorted per directory; an error for a
/// symlink, a hard-linked file or any other entry type.
fn list_tree(root: &Path) -> Result<Vec<String>, RuntimeError> {
    fn walk(
        root: &Path,
        dir: &Path,
        prefix: &str,
        out: &mut Vec<String>,
    ) -> Result<(), RuntimeError> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .map_err(|e| invalid(root, &e.to_string()))?
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        for name in names {
            let path = dir.join(&name);
            let rel = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            let meta = fs::symlink_metadata(&path).map_err(|e| invalid(root, &e.to_string()))?;
            if meta.is_dir() {
                walk(root, &path, &rel, out)?;
            } else if !meta.is_file() {
                return Err(invalid(
                    root,
                    &format!("{rel} is not a regular file or directory"),
                ));
            } else if nlink(&meta) > 1 {
                return Err(invalid(root, &format!("{rel} is hard-linked")));
            } else {
                out.push(rel);
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(root, root, "", &mut files)?;
    Ok(files)
}

#[cfg(unix)]
fn nlink(meta: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    meta.nlink()
}

#[cfg(not(unix))]
fn nlink(_: &fs::Metadata) -> u64 {
    1
}

/// Publication's check of a whole tree: identity, every listed file and no other.
pub(super) fn verify_tree(
    root: &Path,
    node: Option<&str>,
) -> Result<(Manifest, String, Vec<String>), RuntimeError> {
    let (manifest, text) = read_manifest(root)?;
    check_root(root, Some(manifest.version.as_str()), node)?;
    let files: Vec<String> = list_tree(root)?
        .into_iter()
        .filter(|f| f != RUNTIME_MANIFEST)
        .collect();
    if let Some(extra) = files.iter().find(|f| manifest.entry(f).is_none()) {
        return Err(invalid(
            root,
            &format!("{extra} is not in {RUNTIME_MANIFEST}"),
        ));
    }
    if let Some((missing, _, _)) = manifest.files.iter().find(|(p, _, _)| !files.contains(p)) {
        return Err(invalid(root, &format!("{missing} is missing")));
    }
    Ok((manifest, text, files))
}

/// The SHA-256 `sha` of `path`'s bytes against its inventory entry.
pub(super) fn check_bytes(
    root: &Path,
    manifest: &Manifest,
    path: &str,
    sha: &str,
) -> Result<(), RuntimeError> {
    if manifest.entry(path).is_some_and(|e| e.1 == sha) {
        return Ok(());
    }
    Err(invalid(root, &format!("{path} does not match its SHA-256")))
}

/// Whether two manifests describe the same payload.
pub(super) fn same_payload(a: &Manifest, b: &Manifest) -> bool {
    a.version == b.version
        && a.node_floor == b.node_floor
        && a.files.len() == b.files.len()
        && a.files
            .iter()
            .all(|(p, sha, mode)| b.entry(p).is_some_and(|e| &e.1 == sha && e.2 == *mode))
}

#[cfg(test)]
mod tests {
    use super::{is_inventory_path, meets_floor};

    #[test]
    fn floors_compare_by_number() {
        assert!(meets_floor("22.19.0", "22.19.0"));
        assert!(meets_floor("26.1.0", "22.19.0"));
        assert!(!meets_floor("22.9.0", "22.19.0"));
    }

    #[test]
    fn inventory_paths_are_plain_relative() {
        assert!(is_inventory_path("dist/a.mjs"));
        for bad in ["runtime.json", "/a", "a//b", "a/../b", "a\\b", "./a"] {
            assert!(!is_inventory_path(bad), "{bad}");
        }
    }
}
