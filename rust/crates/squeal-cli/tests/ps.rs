//! Row 032-23: the built binary's `squeal ps --json` on the real host. A live host moves between
//! two runs, so this checks the shape, not bytes (the golden in `squeal-ps/tests/snapshot.rs`
//! checks those): the output parses as the snapshot's JSON with its keys in order, and it lists
//! a process this test started whose command line reads as a store process. Nothing of the
//! host's process list is printed or kept.

#![cfg(unix)]

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command};

use squeal_json::Value;

const KEYS: [&str; 17] = [
    "v",
    "at",
    "sampleMs",
    "platform",
    "memory",
    "host",
    "squeal",
    "repositories",
    "heldCommands",
    "orphans",
    "files",
    "unflaggedFiles",
    "flags",
    "unknown",
    "checkouts",
    "storeProcesses",
    // The binary lists Docker's managed containers, as `psCommand`'s default options do.
    "containers",
];

/// A scratch dir and a child that reads as `node <dir>/squeal.mjs store-process <dir>/repo/.git
/// --store code` (`storeProcessOf`), removed and killed on drop. Discovery reads the command line
/// of `node` processes only, so the child is `sh` run through a link named `node`.
struct StoreProcess {
    dir: PathBuf,
    child: Child,
}

impl StoreProcess {
    fn start() -> Self {
        let dir = std::env::temp_dir().join(format!("squeal-ps-binary-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let node = dir.join("node");
        let _ = fs::remove_file(&node);
        std::os::unix::fs::symlink("/bin/sh", &node).unwrap();
        // `; :` keeps the shell alive, so its own command line stays the one read.
        let child = Command::new(&node)
            .args(["-c", "sleep 120; :"])
            .arg(dir.join("squeal.mjs"))
            .args(["store-process"])
            .arg(dir.join("repo/.git"))
            .args(["--store", "code"])
            .spawn()
            .unwrap();
        Self { dir, child }
    }
}

impl Drop for StoreProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn keys(v: &Value) -> Vec<String> {
    match v {
        Value::Object(o) => o
            .iter()
            .map(|(k, _)| k.to_string_lossy().into_owned())
            .collect(),
        other => panic!("not an object: {}", kind(other)),
    }
}

fn kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Int(_) | Value::Real(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn number(v: &Value) -> f64 {
    match v {
        Value::Int(n) => *n as f64,
        Value::Real(n) => *n,
        other => panic!("not a number: {}", kind(other)),
    }
}

#[test]
fn ps_json_reads_the_host_and_finds_this_tests_process() {
    let store = StoreProcess::start();
    let output = Command::new(env!("CARGO_BIN_EXE_squeal"))
        .args(["ps", "--json"])
        .current_dir(&store.dir)
        .output()
        .unwrap();
    // 0 without a flag, 1 with any: either is an answer; the host decides which.
    let code = output.status.code();
    assert!(matches!(code, Some(0 | 1)), "exit {code:?}");
    assert!(output.stderr.is_empty(), "stderr is not empty");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.ends_with("}\n"), "one JSON line");
    let snapshot = squeal_json::parse(text.trim_end()).expect("JSON");
    assert_eq!(keys(&snapshot), KEYS, "the snapshot's keys, in order");
    assert_eq!(number(&snapshot["v"]), 1.0, "the shape version");
    // The window as measured: the 2 s wait and the reads around it.
    let sample = number(&snapshot["sampleMs"]);
    assert!((2_000.0..10_000.0).contains(&sample), "sampleMs {sample}");
    let platform = if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    };
    assert_eq!(snapshot["platform"], platform);
    for key in [
        "repositories",
        "heldCommands",
        "orphans",
        "files",
        "unknown",
        "checkouts",
        "containers",
    ] {
        assert_eq!(kind(&snapshot[key]), "array", "{key}");
    }
    assert_eq!(kind(&snapshot["host"]), "object");
    assert_eq!(
        (number(&snapshot["flags"]) > 0.0),
        code == Some(1),
        "exit 1 exactly when a flag holds"
    );
    let Value::Array(stores) = &snapshot["storeProcesses"] else {
        panic!("storeProcesses is no list");
    };
    let pid = f64::from(store.child.id());
    let ours: Vec<&Value> = stores.iter().filter(|s| number(&s["pid"]) == pid).collect();
    assert_eq!(ours.len(), 1, "this test's store process is listed once");
    assert_eq!(keys(ours[0]), ["pid", "file", "commonDir"]);
    assert_eq!(ours[0]["file"], "code");
    let common = store.dir.join("repo/.git");
    assert_eq!(ours[0]["commonDir"], common.to_str().unwrap());
}

#[cfg(target_os = "linux")]
#[test]
fn ps_locks_json_parses() {
    let output = Command::new(env!("CARGO_BIN_EXE_squeal"))
        .args(["ps", "--locks", "--json"])
        .current_dir(std::env::temp_dir())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8(output.stdout).unwrap();
    let locks = squeal_json::parse(text.trim_end()).expect("JSON");
    assert_eq!(keys(&locks), ["version", "repositories"]);
    assert_eq!(kind(&locks["repositories"]), "array");
}
