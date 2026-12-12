//! The version a harness installs now, as the `older` flag reads it: `claudeLoaded`
//! (`daemon/version.ts`), `codexRuntimeVersion` (`daemon/codex-runtime-version.ts`) and the part
//! of the Codex adapter's `runtimeReadiness` it reads (`harness/codex/adapter/store.ts`,
//! `layout.ts`, `manifest.ts`: `readCurrent`, `checkRoot`). Only whether a runtime root is ready
//! and its version matter here, never the problem's text.

use std::fs;
use std::io::ErrorKind;

use squeal_json::{JsString, Object, Value};
use squeal_policy::status::is_newer_version;

use crate::model::path::join;

const RUNTIME_MANIFEST: &str = "runtime.json";
const PLUGIN_MANIFEST: &str = ".codex-plugin/plugin.json";
const LAUNCHER: &str = "bin/squeal-launcher";
const SEED: &str = "seed";
const HOOKS: [&str; 10] = [
    "session-start",
    "user-prompt-submit",
    "pre-tool-use",
    "post-tool-use",
    "stop",
    "stop-slow",
    "subagent-start",
    "subagent-stop",
    "interrupt",
    "session-end",
];

/// `REQUIRED_ENTRIES`: what every runtime root holds beside `runtime.json`.
fn required_entries() -> Vec<String> {
    let mut entries = vec![
        PLUGIN_MANIFEST.to_owned(),
        "dist/runtime.mjs".to_owned(),
        "dist/cli/squeal.mjs".to_owned(),
    ];
    entries.extend(HOOKS.iter().map(|h| format!("dist/{h}.mjs")));
    entries.push("skills/squeal/SKILL.md".to_owned());
    entries.push(LAUNCHER.to_owned());
    entries
}

/// A file's text as `readFileSync(path, "utf8")` gives it; `Err(true)` when it does not exist
/// (`ENOENT`), `Err(false)` for any other failure.
fn read_text(path: &str) -> Result<String, bool> {
    match fs::read(path) {
        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Err(e) => Err(e.kind() == ErrorKind::NotFound),
    }
}

fn is_plain_version(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

fn js_text(value: Option<&Value>) -> Option<String> {
    // A text with a lone surrogate is never a plain version, nor a path any check matches.
    value
        .and_then(Value::as_js_str)
        .map(|s| s.to_string_lossy().into_owned())
}

/// `claudeLoaded(plugins, marketplace, root)?.version`: the first `squeal@<marketplace>` entry of
/// `installed_plugins.json` with a version and a scope that is `user`, or `project` for `root`.
pub fn claude_loaded(plugins: &str, marketplace: &str, root: Option<&str>) -> Option<String> {
    let text = read_text(&join(&[plugins, "installed_plugins.json"])).ok()?;
    let file = squeal_json::parse(&text).ok()?;
    let entries = file
        .as_object()
        .and_then(|f| f.get("plugins"))
        .and_then(Value::as_object)
        .and_then(|p| p.get(&format!("squeal@{marketplace}")))
        .and_then(Value::as_array)?;
    for entry in entries.iter().filter_map(Value::as_object) {
        let scope = entry.get("scope").and_then(Value::as_js_str);
        let project = entry.get("projectPath").and_then(Value::as_js_str);
        let Some(version) = entry.get("version").and_then(Value::as_js_str) else {
            continue;
        };
        let Some(scope) = scope else { continue };
        let project_root =
            scope == "project" && root.is_some_and(|r| project == Some(&JsString::from(r)));
        if scope == "user" || project_root {
            return Some(version.to_string_lossy().into_owned());
        }
    }
    None
}

/// `codexNewest(plugins, marketplace)`: the newest plain version directory name of
/// `cache/<marketplace>/squeal`.
fn codex_newest(plugins: &str, marketplace: &str) -> Option<String> {
    let dir = join(&[plugins, "cache", marketplace, "squeal"]);
    let entries = fs::read_dir(dir).ok()?;
    let mut newest: Option<String> = None;
    for entry in entries {
        // `readdirSync` fails whole on a read error: no Codex install.
        let name = entry.ok()?.file_name().to_string_lossy().into_owned();
        if is_plain_version(&name) && newest.as_deref().is_none_or(|n| is_newer_version(&name, n)) {
            newest = Some(name);
        }
    }
    newest
}

fn exists(path: &str) -> bool {
    fs::metadata(path).is_ok()
}

/// `process.versions.node`, which `checkRoot` compares with a runtime's Node floor: read only
/// when a floor is compared; `None` (no Node found) meets every floor.
pub type NodeVersion<'a> = &'a dyn Fn() -> Option<String>;

/// `codexRuntimeVersion(plugins, marketplace)`: the runtime a new Codex session can use.
pub fn codex_runtime_version(
    plugins: &str,
    marketplace: &str,
    node: NodeVersion<'_>,
) -> Option<String> {
    let installed = codex_newest(plugins, marketplace)?;
    let root = join(&[plugins, "cache", marketplace, "squeal", &installed]);
    let fixed = exists(&join(&[&root, "hooks", "hooks.json"]))
        && (exists(&join(&[&root, "seed"]))
            || !exists(&join(&[&root, "dist", "cli", "squeal.mjs"])));
    if !fixed {
        return Some(installed);
    }
    let data = join(&[plugins, "data", &format!("squeal-{marketplace}")]);
    let current = current_state(&data, node);
    let seed = check_root(&join(&[&root, SEED]), None, node);
    if let Some(current) = current {
        return match seed {
            Some(seed) if is_newer_version(&seed, &current) => Some(seed),
            _ => Some(current),
        };
    }
    seed
}

/// `runtimeReadiness(...).current`, when ready: `current.json`'s version whose root passes
/// `checkRoot`.
fn current_state(data: &str, node: NodeVersion<'_>) -> Option<String> {
    let text = read_text(&join(&[data, "runtime", "current.json"])).ok()?;
    let value = squeal_json::parse(&text).ok()?;
    let o = value.as_object()?;
    if !is_one(o.get("schema")) {
        return None;
    }
    let version = js_text(o.get("version")).filter(|v| is_plain_version(v))?;
    check_root(&join(&[data, "versions", &version]), Some(&version), node)
}

fn is_one(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::Int(1))) || matches!(value, Some(Value::Real(x)) if *x == 1.0)
}

/// `checkRoot(root, expected, node).version`: `None` where it throws.
fn check_root(root: &str, expected: Option<&str>, node: NodeVersion<'_>) -> Option<String> {
    let text = read_text(&join(&[root, RUNTIME_MANIFEST])).ok()?;
    let (version, floor) = parse_manifest(&text)?;
    let plugin = squeal_json::parse(&read_text(&join(&[root, PLUGIN_MANIFEST])).ok()?).ok()?;
    let plugin = plugin.as_object()?;
    if plugin.get("name").and_then(Value::as_js_str) != Some(&JsString::from("squeal")) {
        return None;
    }
    let named = plugin.get("version").and_then(Value::as_js_str)?;
    if named.as_str() != Some(version.as_str()) || expected.is_some_and(|e| e != version) {
        return None;
    }
    if node().is_some_and(|node| !meets_floor(&node, &floor)) {
        return None;
    }
    let regular = |entry: &str| {
        fs::symlink_metadata(join(&[root, entry])).is_ok_and(|m| m.file_type().is_file())
    };
    required_entries()
        .iter()
        .all(|e| regular(e))
        .then_some(version)
}

/// `meetsFloor(node, floor)`: by part, `Number` of each, a missing part 0.
fn meets_floor(node: &str, floor: &str) -> bool {
    let parts = |t: &str| -> Vec<f64> {
        t.split('.')
            .map(squeal_keys::js_number::string_to_number)
            .collect()
    };
    let (have, need) = (parts(node), parts(floor));
    for i in 0..3 {
        let a = have.get(i).copied().unwrap_or(0.0);
        let b = need.get(i).copied().unwrap_or(0.0);
        // `a !== b`, true for `NaN`; then `a > b`.
        if a != b || a.is_nan() {
            return a > b;
        }
    }
    true
}

/// `parseManifest(root, text)`: the version and Node floor of a valid `runtime.json`, in its
/// canonical spelling only.
fn parse_manifest(text: &str) -> Option<(String, String)> {
    let value = squeal_json::parse(text).ok()?;
    let o = value.as_object()?;
    if !is_one(o.get("schema")) {
        return None;
    }
    let version = js_text(o.get("version")).filter(|v| is_plain_version(v))?;
    let floor = js_text(o.get("nodeFloor")).filter(|v| is_plain_version(v))?;
    let files = o.get("files").and_then(Value::as_object)?;
    let mut inventory: Vec<(String, String, f64)> = Vec::new();
    for (path, entry) in files.iter() {
        let path = path.as_str()?.to_owned();
        if !is_inventory_path(&path) {
            return None;
        }
        let entry = entry.as_object()?;
        let sha = js_text(entry.get("sha256")).filter(|s| is_sha256(s))?;
        let mode = match entry.get("mode") {
            Some(Value::Int(n)) => *n as f64,
            Some(Value::Real(x)) => *x,
            _ => return None,
        };
        if mode != 420.0 && mode != 493.0 {
            return None;
        }
        inventory.push((path, sha, mode));
    }
    let mode_of = |p: &str| inventory.iter().find(|(path, ..)| path == p).map(|e| e.2);
    if required_entries().iter().any(|r| mode_of(r).is_none()) || mode_of(LAUNCHER) != Some(493.0) {
        return None;
    }
    (serialize(&version, &floor, &mut inventory) == text).then_some((version, floor))
}

fn is_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `isInventoryPath`.
fn is_inventory_path(path: &str) -> bool {
    if path == RUNTIME_MANIFEST || path.contains('\\') || path.starts_with('/') {
        return false;
    }
    path.split('/')
        .all(|s| !s.is_empty() && s != "." && s != "..")
}

/// `serializeManifest`: keys in order, files sorted by path (`.sort()`), two-space JSON and a
/// final newline.
fn serialize(version: &str, floor: &str, inventory: &mut [(String, String, f64)]) -> String {
    inventory.sort_by(|a, b| squeal_keys::js::compare_utf16(&a.0, &b.0));
    let mut files = Object::new();
    for (path, sha, mode) in inventory.iter() {
        let mut entry = Object::new();
        entry.insert("sha256", sha.as_str());
        entry.insert("mode", *mode);
        files.insert(path.as_str(), entry);
    }
    let mut manifest = Object::new();
    manifest.insert("schema", 1.0);
    manifest.insert("version", version);
    manifest.insert("nodeFloor", floor);
    manifest.insert("files", files);
    format!(
        "{}\n",
        squeal_json::to_string_pretty(&Value::Object(manifest))
    )
}

#[cfg(test)]
mod tests {
    use super::meets_floor;

    #[test]
    fn floors_compare_by_part() {
        assert!(meets_floor("22.19.0", "22.19.0"));
        assert!(meets_floor("26.1.0", "22.19.0"));
        assert!(!meets_floor("22.18.9", "22.19.0"));
        assert!(meets_floor("22", "22.0.0"));
        assert!(!meets_floor("x.1.0", "22.0.0"));
    }
}
