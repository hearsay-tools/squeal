//! 032-341: drive both shipped CLIs in a throwaway clone, never the source worktree.
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use tempfile::TempDir;

fn bundle() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/claude-code/dist/cli/squeal.mjs")
}

// The Cargo-only macOS job installs no node_modules. start-ready.ts waits
// for a registered ping, not loop.watching(). The subsequent Darwin watch
// imports @parcel/watcher (core/watcher/backend.ts) from the bundle or the
// fixture. The empty fixture cannot provide it. Do not skip a broken install.
fn live_ts() -> bool {
    if !cfg!(target_os = "macos") {
        return true;
    }
    let out = Command::new("node")
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .current_dir(bundle().parent().unwrap())
        .args([
            "--input-type=module",
            "-e",
            r#"
            try { import.meta.resolve('@parcel/watcher') }
            catch (e) { if (e.code === 'ERR_MODULE_NOT_FOUND') process.exit(3); throw e }
        "#,
        ])
        .output()
        .unwrap();
    if out.status.code() == Some(3) {
        eprintln!("TS live comparison unavailable: macOS bundle lacks @parcel/watcher");
        return false;
    }
    assert!(out.status.success(), "{out:?}");
    true
}

fn compare_live<T: std::fmt::Debug + PartialEq>(mut run: impl FnMut(bool) -> T) {
    let rust = run(false);
    if live_ts() {
        assert_eq!(rust, run(true));
    }
}

struct Repo(TempDir);
impl Repo {
    fn new() -> Self {
        let repo = Self(
            tempfile::Builder::new()
                .prefix("at-")
                // Node and Git realpath the root (macOS /tmp is a symlink).
                .tempdir_in(fs::canonicalize("/tmp").unwrap())
                .unwrap(),
        );
        for dir in ["repo", "home", "tmp", "run"] {
            fs::create_dir(repo.0.path().join(dir)).unwrap();
        }
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(repo.0.path().join("run"), fs::Permissions::from_mode(0o700)).unwrap();
        repo.git(&["init", "-q"]);
        repo.git(&["commit", "-qm", "initial", "--allow-empty"]);
        repo
    }
    fn cmd(&self, name: &str) -> Command {
        let mut cmd = Command::new(name);
        let root = self.0.path();
        cmd.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", root.join("home"))
            .env("TMPDIR", root.join("tmp"))
            .env("XDG_RUNTIME_DIR", root.join("run"))
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .current_dir(root.join("repo"));
        cmd
    }
    fn git(&self, args: &[&str]) -> String {
        let out = self
            .cmd("git")
            .env("GIT_AUTHOR_DATE", "2026-10-10T00:00:00Z")
            .env("GIT_COMMITTER_DATE", "2026-10-10T00:00:00Z")
            .args([
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.invalid",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    }
    fn cli(&self, ts: bool, args: &[&str]) -> Output {
        let mut c = if ts {
            let mut cmd = self.cmd("node");
            let sample = self.0.path().join("sample.mjs");
            if sample.exists() {
                cmd.arg("--import").arg(sample);
            }
            cmd.arg("--disable-warning=ExperimentalWarning")
                .arg(bundle());
            cmd
        } else {
            self.cmd(env!("CARGO_BIN_EXE_squeal"))
        };
        c.args(args).output().unwrap()
    }
}
#[test]
fn usage_and_clean_head() {
    let repo = Repo::new();
    for args in [
        &["status", "--at"][..],
        &["status", "--at=HEAD", "--notes"],
        &["status", "--at=HEAD", "--all-missing"],
        &["status", "--at=HEAD", "--timeout=2"],
        &["status", "--at=HEAD", "--wait=no"],
        &["status", "--at", "not-a-commit"],
        &["status", "--at", "HEAD"],
    ] {
        let rust = repo.cli(false, args);
        assert_eq!(rust.status.code(), Some(2));
        let ts = repo.cli(true, args);
        // The native cutover has its own update stanza (032-346). Keep the
        // surrounding help and every status error byte-identical to TS.
        let expected = String::from_utf8(ts.stderr).unwrap().replace(
            "  squeal update                 Update the plugin in every harness that has it, to one
                                version, the fixed Codex plugin's runtime, and the
                                launcher install.sh put on the PATH\n",
            "  squeal update [--yes] [--version <tag>] [--prerelease] [--check] [--rollback]
                [--source <url-or-dir>]
                                List and stop all Squeal daemons, then switch to a
                                verified native bundle, or restore TypeScript.
                                --check reports only; scripts must pass --yes.\n",
        );
        assert_eq!(
            String::from_utf8(rust.stderr).unwrap(),
            expected,
            "{args:?}"
        );
    }
}

use squeal_json::Value;
const PASS: &str = "import test from 'node:test';test('works',()=>{})";
const FAIL: &str = "import test from 'node:test';test('broken',()=>{throw Error('ouch')})";
impl Repo {
    fn put(&self, path: &str, data: &str) {
        fs::write(self.0.path().join("repo").join(path), data).unwrap();
    }
    fn pair(before: &str, after: &str) -> Self {
        Self::fixture(before, after, PASS, "{}")
    }
    fn fixture(before: &str, after: &str, b: &str, manifest: &str) -> Self {
        let repo = Self::new();
        repo.put("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}"#);
        repo.put("package.json", manifest);
        repo.put("a.test.mjs", before);
        repo.put("b.test.mjs", b);
        repo.put("unused.txt", "no test reads me");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "base"]);
        repo.put("a.test.mjs", after);
        repo.git(&["commit", "-qam", "change"]);
        repo
    }
    fn start(&self, ts: bool) {
        self.output(ts, &["start"], 0);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(15);
        loop {
            let status = self.cli(ts, &["status", "--json"]);
            let v =
                squeal_json::parse(&String::from_utf8_lossy(&status.stdout)).unwrap_or(Value::Null);
            // Native start already confirmed the registration. Give both
            // implementations a listed inventory before timing the call.
            if (!ts || v["daemon"]["state"] == "alive")
                && v["testFilesListed"].as_bool() == Some(true)
            {
                return;
            }
            if std::time::Instant::now() >= until {
                panic!("ts={ts} fixture did not register and list files: {status:?}");
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    fn diagnostics(&self) {
        eprintln!("TS status: {:?}", self.cli(true, &["status", "--json"]));
        let dir = self.0.path().join("repo/.git/squeal/logs");
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            if entry.file_name().to_string_lossy().starts_with("daemon-") {
                eprintln!(
                    "{:?}: {:?}",
                    entry.file_name(),
                    fs::read_to_string(entry.path())
                );
            }
        }
    }
    fn output(&self, ts: bool, args: &[&str], code: i32) -> String {
        let out = self.cli(ts, args);
        assert_eq!(out.status.code(), Some(code), "ts={ts}, {args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap()
    }
    fn json(&self, ts: bool, args: &[&str], code: i32) -> Value {
        let mut args = args.to_vec();
        args.push("--json");
        squeal_json::parse(&self.output(ts, &args, code)).unwrap()
    }
}
fn normalized(v: &Value) -> String {
    let t = squeal_json::to_string_pretty(v);
    regex::Regex::new(r#"("(?:usedMs|checkoutMs|inputCheckMs|startedAt|ran)": )\d+"#)
        .unwrap()
        .replace_all(&t, "${1}0")
        .into_owned()
}
#[test]
fn read_only_comparison_and_proof_hint() {
    let r = Repo::pair(FAIL, PASS);
    let initial = r.git(&["worktree", "list", "--porcelain"]);
    let args = ["status", "--at=HEAD~1"];
    let rust = r.json(false, &args, 3);
    assert!(!r.0.path().join("repo/.git/squeal").exists());
    assert_eq!(normalized(&rust), normalized(&r.json(true, &args, 3)));
    r.put("new file.test.mjs", PASS);
    let dirty = [
        "status",
        "--at",
        "HEAD",
        "new file.test.mjs",
        "unused.txt",
        "missing",
    ];
    assert_eq!(
        normalized(&r.json(false, &dirty, 3)),
        normalized(&r.json(true, &dirty, 3))
    );
    for flag in [vec![], vec!["--full"]] {
        let mut args = args.to_vec();
        args.extend(flag);
        let text = |ts| {
            regex::Regex::new(r"\d+\.\d s \(checked against the commit in \d+ ms\)")
                .unwrap()
                .replace_all(&r.output(ts, &args, 3), "<elapsed>")
                .into_owned()
        };
        assert_eq!(text(false), text(true));
    }
    assert_eq!(initial, r.git(&["worktree", "list", "--porcelain"]));
    assert_eq!(
        r.git(&["status", "--porcelain"]),
        "?? \"new file.test.mjs\"\n"
    );
}
mod live;
