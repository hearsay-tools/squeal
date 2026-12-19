//! `squeal init --harness codex --print-launcher-config` and `--trust` (row 032-336). Every
//! run is isolated in a temporary directory: the launcher runs from a copy of the binary placed
//! in a fixed-plugin layout, and trust talks to a fake `codex app-server` first on `PATH`, so no
//! real Codex is ever started and nothing under a real `CODEX_HOME` is read or written.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use squeal_json::parse;

use super::Repo;

/// The repository's Codex `hooks.json`, as the fixed plugin ships it.
fn hooks_json() -> String {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/codex/hooks/hooks.json");
    fs::read_to_string(path).unwrap()
}

/// A fixed plugin at `root`: manifest, `hooks/hooks.json` and `seed/`.
fn fixed_plugin(root: &Path) {
    fs::create_dir_all(root.join(".codex-plugin")).unwrap();
    fs::write(
        root.join(".codex-plugin/plugin.json"),
        "{\"name\":\"squeal\",\"version\":\"1.0.4\"}\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("hooks")).unwrap();
    fs::write(root.join("hooks/hooks.json"), hooks_json()).unwrap();
    fs::create_dir_all(root.join("seed")).unwrap();
}

/// A copy of the binary at `<dir>/bin/squeal`.
fn binary_in(r: &Repo, dir: &Path) -> PathBuf {
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let copy = bin.join("squeal");
    // Only the writer process holds the writable fd. A concurrent fork from the
    // test binary must not inherit it and make exec fail with ETXTBSY.
    assert!(
        r.command("cp")
            .arg(env!("CARGO_BIN_EXE_squeal"))
            .arg(&copy)
            .status()
            .unwrap()
            .success()
    );
    copy
}

fn output(cmd: &mut Command) -> (i32, String, String) {
    let Output {
        status,
        stdout,
        stderr,
    } = cmd.output().unwrap();
    (
        status.code().unwrap_or(-1),
        String::from_utf8(stdout).unwrap(),
        String::from_utf8(stderr).unwrap(),
    )
}

fn home(r: &Repo) -> PathBuf {
    r.0.path().join("home")
}

#[test]
fn launcher_config_names_the_plugin_beside_the_binary_and_writes_nothing() {
    let r = Repo::new();
    let plugin = r.0.path().join("plugin");
    fixed_plugin(&plugin);
    let bin = binary_in(&r, &plugin);
    let alias_dir = r.0.path().join("alias");
    fs::create_dir_all(&alias_dir).unwrap();
    let link = alias_dir.join("squeal-link");
    std::os::unix::fs::symlink(&bin, &link).unwrap();
    let (code, stdout, stderr) = output(r.command(link.to_str().unwrap()).args([
        "init",
        "--harness",
        "codex",
        "--print-launcher-config",
    ]));
    assert_eq!((code, stderr.as_str()), (0, ""), "{stdout}");
    let root = fs::canonicalize(&plugin).unwrap();
    let root = root.to_str().unwrap();
    let data = home(&r).join(".codex/plugins/data/squeal-hearsay");
    let exported = format!(
        "export PLUGIN_ROOT=\"{root}\" PLUGIN_DATA=\"{}\"; ",
        data.to_str().unwrap()
    );
    let config = parse(&stdout).unwrap();
    let declared = parse(&hooks_json()).unwrap();
    let mut keys: Vec<String> = declared["hooks"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(event, _)| format!("hooks.{event}"))
        .collect();
    keys.push("hooks.state".to_owned());
    let got: Vec<String> = config
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, _)| k.to_string())
        .collect();
    assert_eq!(got, keys);
    let mut commands = 0;
    for (key, groups) in config.as_object().unwrap().iter() {
        if key == "hooks.state" {
            continue;
        }
        for group in groups.as_array().unwrap() {
            for handler in group["hooks"].as_array().unwrap() {
                let command = handler["command"].as_str().unwrap();
                assert!(command.starts_with(&exported), "{command}");
                assert!(!command.contains("${PLUGIN_ROOT}"), "{command}");
                commands += 1;
            }
        }
    }
    let state = config["hooks.state"].as_object().unwrap();
    assert_eq!(state.len(), commands);
    for (key, trust) in state.iter() {
        assert!(key.to_string().starts_with("/<session-flags>/config.toml:"));
        assert!(
            trust["trusted_hash"]
                .as_str()
                .unwrap()
                .starts_with("sha256:")
        );
    }
    // Writes nothing: no config in the repository, no Codex home.
    assert!(!r.root().join("squeal.config.json").exists());
    assert!(!home(&r).join(".codex").exists());

    let mut cmd = r.command(bin.to_str().unwrap());
    cmd.env("PLUGIN_DATA", "/elsewhere/data").args([
        "init",
        "--harness",
        "codex",
        "--print-launcher-config",
    ]);
    let (code, stdout, _) = output(&mut cmd);
    assert_eq!(code, 0);
    assert!(stdout.contains(&format!(
        "export PLUGIN_ROOT=\\\"{root}\\\" PLUGIN_DATA=\\\"/elsewhere/data\\\"; "
    )));
}

#[test]
fn launcher_config_falls_back_to_the_newest_cached_plugin_or_fails() {
    let r = Repo::new();
    let bin = binary_in(&r, &r.0.path().join("lone"));
    let args = ["init", "--harness", "codex", "--print-launcher-config"];
    let (code, stdout, stderr) = output(r.command(bin.to_str().unwrap()).args(args));
    assert_eq!((code, stdout.as_str()), (1, ""));
    assert_eq!(
        stderr,
        "squeal init: the Codex plugin (plugins/codex) is not installed beside this CLI\n"
    );
    let cache = home(&r).join(".codex/plugins/cache/hearsay/squeal");
    for version in ["0.1.9", "0.1.10"] {
        fixed_plugin(&cache.join(version));
    }
    fs::create_dir_all(cache.join("0.2.0-beta")).unwrap();
    let (code, stdout, stderr) = output(r.command(bin.to_str().unwrap()).args(args));
    assert_eq!((code, stderr.as_str()), (0, ""));
    let newest = cache.join("0.1.10");
    assert!(stdout.contains(&format!("PLUGIN_ROOT=\\\"{}\\\"", newest.to_str().unwrap())));
}

/// A fake `codex app-server` that lists the hooks in `$FAKE_STATE`, trusts what
/// `config/batchWrite` names, and logs every message it reads to `$FAKE_LOG`.
const FAKE_CODEX: &str = r#"#!/usr/bin/env python3
import json, os, sys
state = os.environ["FAKE_STATE"]
log = open(os.environ["FAKE_LOG"], "a")
def load():
    with open(state) as f:
        return json.load(f)
if sys.argv[1:] != ["app-server"]:
    sys.exit(9)
for line in sys.stdin:
    log.write(line); log.flush()
    msg = json.loads(line)
    if "id" not in msg:
        continue
    method = msg["method"]
    if method == "initialize":
        result = {"userAgent": "fake"}
    elif method == "hooks/list":
        result = {"data": [{"cwd": msg["params"]["cwds"][0], "hooks": load(), "warnings": []}]}
    elif method == "config/batchWrite":
        hooks = load()
        edits = {e["keyPath"].split('"')[1]: e["value"] for e in msg["params"]["edits"]}
        for h in hooks:
            if edits.get(h["key"]) == h["currentHash"]:
                h["trustStatus"] = "trusted"
        with open(state, "w") as f:
            json.dump(hooks, f)
        result = {"status": "ok", "filePath": "/fake/config.toml"}
    else:
        print(json.dumps({"id": msg["id"], "error": {"message": "unknown " + method}}), flush=True)
        continue
    print(json.dumps({"method": "thread/note", "params": {}}), flush=True)
    print(json.dumps({"id": msg["id"], "result": result}), flush=True)
"#;

struct Fake {
    bin: PathBuf,
    state: PathBuf,
    log: PathBuf,
}

impl Fake {
    fn new(r: &Repo, script: &str) -> Self {
        let dir = r.0.path().join("fake");
        let bin = dir.join("bin");
        fs::create_dir_all(&bin).unwrap();
        let codex = bin.join("codex");
        assert!(
            r.command("/bin/sh")
                .args([
                    "-c",
                    r#"printf '%s' "$1" > "$2" && chmod 755 "$2""#,
                    "sh",
                    script
                ])
                .arg(&codex)
                .status()
                .unwrap()
                .success()
        );
        let hook = |key: &str, event: &str, status: &str, plugin: &str| {
            format!(
                r#"{{"key":"{plugin}:hooks/hooks.json:{key}","eventName":"{event}","command":"node {event}.mjs","currentHash":"sha256:{key}","trustStatus":"{status}","pluginId":"{plugin}","source":"plugin"}}"#
            )
        };
        let hooks = [
            hook(
                "session_start:0:0",
                "sessionStart",
                "untrusted",
                "squeal@hearsay",
            ),
            hook(
                "post_tool_use:0:0",
                "postToolUse",
                "modified",
                "squeal@hearsay",
            ),
            hook("stop:0:0", "stop", "trusted", "squeal@hearsay"),
            hook("stop:0:0", "stop", "trusted", "squeal@squeal"),
            hook("stop:0:0", "stop", "untrusted", "other@market"),
        ];
        let state = dir.join("state.json");
        fs::write(&state, format!("[{}]", hooks.join(","))).unwrap();
        Self {
            bin,
            state,
            log: dir.join("log.jsonl"),
        }
    }

    fn run(&self, r: &Repo, args: &[&str]) -> (i32, String, String) {
        let mut cmd = r.command(env!("CARGO_BIN_EXE_squeal"));
        cmd.env("PATH", format!("{}:/usr/bin:/bin", self.bin.display()))
            .env("FAKE_STATE", &self.state)
            .env("FAKE_LOG", &self.log)
            .args(args);
        output(&mut cmd)
    }

    fn methods(&self) -> Vec<String> {
        fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .map(|l| parse(l).unwrap()["method"].as_str().unwrap().to_owned())
            .collect()
    }
}

#[test]
fn trust_asks_codex_to_trust_exactly_the_pending_hooks() {
    let r = Repo::new();
    let fake = Fake::new(&r, FAKE_CODEX);
    let (code, stdout, stderr) = fake.run(&r, &["init", "--harness", "codex", "--trust", "--yes"]);
    assert_eq!((code, stderr.as_str()), (0, ""), "{stdout}");
    let previous = "squeal init: Codex still has the previous squeal@squeal, 1 of its 1 hooks trusted; with no Codex session running, remove it:\n  codex plugin remove squeal@squeal\n  codex plugin marketplace remove squeal\n";
    let pending = format!(
        "squeal init: Codex has not trusted 2 hooks of squeal@hearsay:\n  {:<16}  {:<9}  sha256:session_start:0:0\n    node sessionStart.mjs\n  {:<16}  {:<9}  sha256:post_tool_use:0:0\n    node postToolUse.mjs\n",
        "SessionStart", "untrusted", "PostToolUse", "modified"
    );
    let after = format!(
        "squeal init: Codex wrote the trust to /fake/config.toml; its hooks now:\n  {:<16}  trusted\n  {:<16}  trusted\n  {:<16}  trusted\n",
        "SessionStart", "PostToolUse", "Stop"
    );
    assert!(
        stdout.ends_with(&format!("{previous}{pending}{after}")),
        "{stdout}"
    );
    assert_eq!(
        fake.methods(),
        [
            "initialize",
            "initialized",
            "hooks/list",
            "config/batchWrite",
            "hooks/list"
        ]
    );
    let log = fs::read_to_string(&fake.log).unwrap();
    let write = parse(log.lines().nth(3).unwrap()).unwrap();
    assert_eq!(
        write["params"],
        parse(r#"{"edits":[
            {"keyPath":"hooks.state.\"squeal@hearsay:hooks/hooks.json:session_start:0:0\".trusted_hash","value":"sha256:session_start:0:0","mergeStrategy":"replace"},
            {"keyPath":"hooks.state.\"squeal@hearsay:hooks/hooks.json:post_tool_use:0:0\".trusted_hash","value":"sha256:post_tool_use:0:0","mergeStrategy":"replace"}],
            "reloadUserConfig":true}"#)
        .unwrap()
    );
    assert_eq!(
        parse(log.lines().next().unwrap()).unwrap()["params"],
        parse(r#"{"clientInfo":{"name":"squeal","title":null,"version":"0"}}"#).unwrap()
    );

    let (code, stdout, _) = fake.run(&r, &["init", "--harness", "codex", "--trust", "--yes"]);
    assert_eq!(code, 0);
    assert!(stdout.ends_with(
        "squeal init: every hook of squeal@hearsay is trusted in Codex; nothing to do\n"
    ));
    assert!(!home(&r).join(".codex").exists());
}

#[test]
fn trust_without_yes_or_a_terminal_changes_nothing() {
    let r = Repo::new();
    let fake = Fake::new(&r, FAKE_CODEX);
    let (code, stdout, stderr) = fake.run(&r, &["init", "--harness", "codex", "--trust"]);
    assert_eq!(code, 1, "{stdout}");
    assert!(stdout.contains("Codex has not trusted 2 hooks of squeal@hearsay:"));
    assert_eq!(
        stderr,
        "squeal init: no terminal to ask on; rerun with --yes to trust them, or use /hooks in the Codex TUI; nothing changed\n"
    );
    assert_eq!(fake.methods(), ["initialize", "initialized", "hooks/list"]);
}

#[test]
fn trust_reports_a_codex_that_lists_nothing_exits_or_is_missing() {
    let r = Repo::new();
    let fake = Fake::new(&r, FAKE_CODEX);
    fs::write(&fake.state, "[]").unwrap();
    let (code, _, stderr) = fake.run(&r, &["init", "--harness", "codex", "--trust", "--yes"]);
    assert_eq!(code, 1);
    assert_eq!(
        stderr,
        "squeal init: Codex lists no hooks of squeal@hearsay; install the plugin first:\n  codex plugin marketplace add hearsay-tools/marketplace\n  codex plugin add squeal@hearsay\n"
    );

    let dead = Fake::new(
        &r,
        "#!/bin/sh\nprintf '\\033[31mboom\\033[0m\\n' >&2\nexit 3\n",
    );
    let (code, _, stderr) = dead.run(&r, &["init", "--harness", "codex", "--trust", "--yes"]);
    assert_eq!(code, 1);
    assert_eq!(
        stderr,
        "squeal init: codex app-server exited (code 3): boom\n"
    );

    // No `codex` on PATH at all: an empty directory only.
    let empty = r.0.path().join("empty");
    fs::create_dir_all(&empty).unwrap();
    let mut cmd = r.command(env!("CARGO_BIN_EXE_squeal"));
    cmd.env("PATH", &empty)
        .args(["init", "--harness", "codex", "--trust", "--yes"]);
    let (code, _, stderr) = output(&mut cmd);
    assert_eq!(code, 1);
    assert_eq!(
        stderr,
        "squeal init: codex is not on PATH; install the Codex CLI, or trust the hooks with /hooks in the Codex TUI\n"
    );
}

#[test]
fn runtime_status_reports_missing_seed_without_preparing_data() {
    let r = Repo::new();
    let root = r.0.path().join("plugin");
    fixed_plugin(&root);
    let status = r.run(
        &[
            "codex-runtime",
            "status",
            "--plugin-root",
            root.to_str().unwrap(),
            "--json",
        ],
        1,
    );
    let value = parse(&status).unwrap();
    assert_eq!(value["adapter"]["version"], "1.0.4");
    assert!(value["selected"].is_null());
    assert!(!home(&r).exists());
}
mod runtime;
