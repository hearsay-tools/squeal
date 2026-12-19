//! The runtime store against real trees in a temporary data directory: readiness, seed
//! retention, monotonic selection and the selection lock. Node is passed in, never probed.

use std::fs;
use std::path::Path;

use sha2::{Digest, Sha256};
use squeal_json::{Object, Value};
use tempfile::tempdir;

use super::{readiness, select_new};
use crate::init::codex::hash::hex;

const NODE: Option<&str> = Some("22.19.0");

const ENTRIES: [&str; 15] = [
    ".codex-plugin/plugin.json",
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
    "bin/squeal-launcher",
];

/// A complete runtime tree of `version` at `root`, with its canonical `runtime.json`.
fn runtime(root: &Path, version: &str, floor: &str) {
    let mut listed: Vec<(String, String, i64)> = Vec::new();
    for entry in ENTRIES {
        let text = if entry == ".codex-plugin/plugin.json" {
            format!("{{\"name\":\"squeal\",\"version\":\"{version}\"}}\n")
        } else {
            format!("// {entry} {version}\n")
        };
        let path = root.join(entry);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &text).unwrap();
        let mode = if entry == "bin/squeal-launcher" {
            0o755
        } else {
            0o644
        };
        crate::init::codex::publish::set_mode(&path, mode).unwrap();
        listed.push((
            entry.to_owned(),
            hex(&Sha256::digest(text.as_bytes())),
            mode,
        ));
    }
    listed.sort();
    let mut files = Object::new();
    for (path, sha, mode) in listed {
        let mut e = Object::new();
        e.insert("sha256", sha);
        e.insert("mode", mode);
        files.insert(path, Value::Object(e));
    }
    let mut m = Object::new();
    m.insert("schema", 1_i64);
    m.insert("version", version);
    m.insert("nodeFloor", floor);
    m.insert("files", Value::Object(files));
    let text = format!("{}\n", squeal_json::to_string_pretty(&Value::Object(m)));
    fs::write(root.join("runtime.json"), text).unwrap();
}

/// A fixed plugin with a seed of `seed`.
fn plugin(root: &Path, seed: &str) {
    fs::create_dir_all(root.join("hooks")).unwrap();
    fs::write(root.join("hooks/hooks.json"), "{\"hooks\":{}}\n").unwrap();
    fs::create_dir_all(root.join(".codex-plugin")).unwrap();
    fs::write(
        root.join(".codex-plugin/plugin.json"),
        "{\"name\":\"squeal\",\"version\":\"1.0.4\"}\n",
    )
    .unwrap();
    runtime(&root.join("seed"), seed, "22.19.0");
}

fn current(data: &Path) -> String {
    fs::read_to_string(data.join("runtime/current.json")).unwrap()
}

#[test]
fn first_selection_retains_the_seed_and_selects_it_once() {
    let dir = tempdir().unwrap();
    let (root, data) = (dir.path().join("plugin"), dir.path().join("data"));
    plugin(&root, "0.1.5");
    let before = readiness(&root, &data, NODE);
    assert_eq!(
        before.current.problem.as_deref(),
        Some("no runtime is selected")
    );
    assert!(before.seed.ready() && before.ready());
    assert_eq!(before.selected().as_deref(), Some("0.1.5"));
    assert_eq!(before.adapter_version.as_deref(), Some("1.0.4"));

    let first = select_new(&root, &data, NODE).unwrap();
    assert_eq!((first.version.as_str(), first.source), ("0.1.5", "seed"));
    assert_eq!(first.root, data.join("versions/0.1.5"));
    assert_eq!(current(&data), "{\"schema\":1,\"version\":\"0.1.5\"}\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(data.join("versions/0.1.5/bin/squeal-launcher"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755);
    }
    let again = select_new(&root, &data, NODE).unwrap();
    assert_eq!((again.version.as_str(), again.source), ("0.1.5", "current"));
    assert!(readiness(&root, &data, NODE).current.ready());
    // No staging leftovers.
    let names: Vec<String> = fs::read_dir(data.join("versions"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["0.1.5"]);
}

#[test]
fn a_newer_seed_advances_current_and_an_older_one_does_not() {
    let dir = tempdir().unwrap();
    let (root, data) = (dir.path().join("plugin"), dir.path().join("data"));
    runtime(&data.join("versions/0.1.5"), "0.1.5", "22.19.0");
    fs::create_dir_all(data.join("runtime")).unwrap();
    fs::write(
        data.join("runtime/current.json"),
        "{\"schema\":1,\"version\":\"0.1.5\"}\n",
    )
    .unwrap();
    plugin(&root, "0.1.6");
    let chosen = select_new(&root, &data, NODE).unwrap();
    assert_eq!((chosen.version.as_str(), chosen.source), ("0.1.6", "seed"));
    assert_eq!(current(&data), "{\"schema\":1,\"version\":\"0.1.6\"}\n");

    let older = dir.path().join("older");
    plugin(&older, "0.1.4");
    let kept = select_new(&older, &data, NODE).unwrap();
    assert_eq!((kept.version.as_str(), kept.source), ("0.1.6", "current"));
    assert_eq!(current(&data), "{\"schema\":1,\"version\":\"0.1.6\"}\n");
}

#[test]
fn node_below_the_floor_or_a_changed_byte_selects_nothing() {
    let dir = tempdir().unwrap();
    let (root, data) = (dir.path().join("plugin"), dir.path().join("data"));
    plugin(&root, "0.1.5");
    let old = readiness(&root, &data, Some("20.0.0"));
    assert!(!old.ready());
    assert_eq!(
        old.seed.problem.as_deref(),
        Some("Squeal runtime 0.1.5 needs Node 22.19.0 or later; this hook runs Node 20.0.0.")
    );
    let none = readiness(&root, &data, None);
    assert!(none.seed.problem.unwrap().ends_with("no node is on PATH."));
    let err = select_new(&root, &data, Some("20.0.0")).unwrap_err();
    assert!(
        err.message
            .starts_with("No usable Squeal runtime. Installed: none."),
        "{}",
        err.message
    );

    fs::write(root.join("seed/dist/stop.mjs"), "// changed\n").unwrap();
    let err = select_new(&root, &data, NODE).unwrap_err();
    assert!(
        err.message
            .ends_with("dist/stop.mjs does not match its SHA-256"),
        "{}",
        err.message
    );
    assert!(!data.join("runtime/current.json").exists());
}

#[test]
fn a_runtime_json_in_another_spelling_is_not_a_runtime() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("plugin");
    plugin(&root, "0.1.5");
    let path = root.join("seed/runtime.json");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.trim_end()).unwrap();
    let r = readiness(&root, &dir.path().join("data"), NODE);
    assert!(
        r.seed
            .problem
            .unwrap()
            .ends_with("runtime.json is not in its canonical form")
    );
}

#[test]
fn a_held_selection_lock_answers_busy_and_changes_nothing() {
    let dir = tempdir().unwrap();
    let (root, data) = (dir.path().join("plugin"), dir.path().join("data"));
    plugin(&root, "0.1.5");
    fs::create_dir_all(data.join("runtime")).unwrap();
    let holder = rusqlite::Connection::open(data.join("runtime/current.json.sqlite")).unwrap();
    holder.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let err = select_new(&root, &data, NODE).unwrap_err();
    assert!(
        err.message.contains("is busy. Retry this hook or command"),
        "{}",
        err.message
    );
    assert!(!data.join("runtime/current.json").exists());
    drop(holder);
    assert_eq!(select_new(&root, &data, NODE).unwrap().source, "seed");
}
