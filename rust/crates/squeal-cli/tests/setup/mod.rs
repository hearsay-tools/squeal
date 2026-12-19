//! Run the real CLI with no inherited harness paths or sessions.
mod choices;
mod codex;
mod projects;
use squeal_json::{Value, parse};
use std::{fs, path::Path, process::Command};
use tempfile::{TempDir, tempdir};

struct Repo(TempDir);
impl Repo {
    fn new() -> Self {
        let repo = Self(tempdir().unwrap());
        fs::create_dir(repo.root()).unwrap();
        repo.git(&["init", "-q"]);
        repo
    }
    fn root(&self) -> std::path::PathBuf {
        self.0
            .path()
            .join("project")
            .canonicalize()
            .unwrap_or_else(|_| self.0.path().join("project"))
    }
    fn command(&self, bin: &str) -> Command {
        let mut cmd = Command::new(bin);
        let home = self.0.path().join("home");
        cmd.env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &home)
            .current_dir(self.root());
        for (key, dir) in [
            ("CLAUDE_CONFIG_DIR", ".claude"),
            ("CODEX_HOME", ".codex"),
            ("XDG_DATA_HOME", "data"),
            ("XDG_CONFIG_HOME", "config"),
            ("XDG_STATE_HOME", "state"),
        ] {
            cmd.env(key, home.join(dir));
        }
        cmd
    }
    fn git(&self, args: &[&str]) {
        assert!(self.command("git").args(args).status().unwrap().success());
    }
    fn put(&self, path: &str, text: &str) {
        let path = self.root().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn read(&self, path: impl AsRef<Path>) -> String {
        fs::read_to_string(self.root().join(path)).unwrap()
    }
    fn run(&self, args: &[&str], code: i32) -> String {
        let out = self
            .command(env!("CARGO_BIN_EXE_squeal"))
            .args(args)
            .output()
            .unwrap();
        let stdout = String::from_utf8(out.stdout).unwrap();
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert_eq!(
            out.status.code(),
            Some(code),
            "{args:?}\n{stdout}\n{stderr}"
        );
        if code == 0 {
            assert_eq!(stderr, "");
        }
        stdout + &stderr
    }
    fn plan(&self) -> Value {
        parse(&self.run(&["setup", "--plan", "--json"], 0)).unwrap()
    }
}

#[test]
fn migrates_claude_without_overwriting_other_settings_or_reseeding() {
    let r = Repo::new();
    r.put(
        ".claude/settings.json",
        "{\n\t\"enabledPlugins\": {\"other\": true, \"squeal@squeal\": true}\n}",
    );
    r.put(
        "package.json",
        r#"{"scripts":{"unit":"node --import tsx --test 'test/**/*.ts'"}}"#,
    );
    let out = r.run(&["init"], 0);
    assert!(out.contains("claude plugin uninstall squeal@squeal"));
    let settings = r.read(".claude/settings.json");
    assert!(settings.contains("\n\t\"enabledPlugins\""));
    let data = parse(&settings).unwrap();
    assert_eq!(data["enabledPlugins"]["other"], Value::Bool(true));
    assert!(data["enabledPlugins"]["squeal@squeal"].is_null());
    assert_eq!(data["enabledPlugins"]["squeal@hearsay"], Value::Bool(true));
    assert_eq!(
        data["extraKnownMarketplaces"]["hearsay"]["source"]["repo"],
        "hearsay-tools/marketplace"
    );
    let config = r.read("squeal.config.json");
    assert_eq!(parse(&config).unwrap()["nodeTest"][0]["argv"][1], "tsx");
    r.run(&["init", "--harness=claude-code"], 0);
    assert_eq!(settings, r.read(".claude/settings.json"));
    assert_eq!(config, r.read("squeal.config.json"));
}

#[test]
fn plan_is_read_only_and_check_counts_untracked_config() {
    let r = Repo::new();
    let plan = r.plan();
    assert_eq!(plan["root"], r.root().to_str().unwrap());
    assert_eq!(plan["schemaVersion"], 1);
    assert_eq!(
        plan["outdated"][0],
        "squeal.config.json is missing: worktrees run on defaults"
    );
    assert_eq!(
        r.run(&["setup", "--check", "--json"], 1),
        squeal_json::to_string_pretty(&plan) + "\n"
    );
    assert!(!r.root().join("squeal.config.json").exists());
    r.run(&["init", "--harness", "antigravity"], 0);
    assert_eq!(r.read("squeal.config.json"), "{}\n");
    assert!(!r.root().join(".claude").exists());
    assert!(r.run(&["setup", "--check"], 1).contains("not tracked"));
    r.git(&["add", "squeal.config.json"]);
    r.run(&["setup", "--check"], 0);
    assert!(!r.0.path().join("home").exists());
}
