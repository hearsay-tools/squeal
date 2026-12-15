//! Compare each command on a disposable worktree against live TypeScript when
//! installed. Rust-only CI also exercises the binary and the focused assertions.
use std::{fs, path::Path, process::Command};
use tempfile::{TempDir, tempdir};
mod store;

fn repo() -> TempDir {
    let dir = tempdir().unwrap();
    fs::create_dir(dir.path().join(".git")).unwrap();
    dir
}

fn compare(dir: &TempDir, config: Option<&str>, args: &[&str], code: i32) -> String {
    compare_with(dir, config, args, code, &[])
}

fn compare_with(
    dir: &TempDir,
    config: Option<&str>,
    args: &[&str],
    code: i32,
    env: &[(&str, &str)],
) -> String {
    let root = dir.path().canonicalize().unwrap();
    if let Some(text) = config {
        fs::write(root.join("squeal.config.json"), text).unwrap();
    }
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap();
    let run = |cmd: &mut Command| {
        cmd.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("XDG_CONFIG_HOME", root.join("xdg"))
            .envs(env.iter().copied())
            .current_dir(&root)
            .arg("checks")
            .args(args)
            .output()
            .unwrap()
    };
    let db = root.join(".git/squeal/store.sqlite");
    let before = fs::read(&db).ok();
    let actual = run(&mut Command::new(env!("CARGO_BIN_EXE_squeal")));
    assert_eq!(fs::read(&db).ok(), before, "checks changed the database");
    assert_eq!(actual.status.code(), Some(code), "{config:?}: {actual:?}");
    if source.join("node_modules/tsx").exists() {
        // Resolve `--import tsx` from the checkout, not the fixture's cwd.
        let expected = run(Command::new("node")
            .arg("--disable-warning=ExperimentalWarning")
            .arg("--import")
            .arg(source.join("node_modules/tsx/dist/loader.mjs"))
            .arg(source.join("src/cli/index.ts")));
        assert_eq!(actual, expected, "config={config:?}");
    }
    if code == 0 {
        assert!(actual.stderr.is_empty());
        String::from_utf8(actual.stdout).unwrap()
    } else {
        assert!(actual.stdout.is_empty());
        String::from_utf8(actual.stderr).unwrap()
    }
}

fn checks(config: &str) -> String {
    compare(&repo(), Some(config), &[], 0)
}

#[test]
fn errors_precede_the_policy_read() {
    let dir = tempdir().unwrap();
    assert_eq!(
        compare(&dir, None, &["--json", "extra"], 2),
        "squeal checks: unknown argument \"--json\"\nUsage: squeal checks\n"
    );
    assert!(compare(&dir, None, &[], 1).ends_with(" is not inside a git worktree\n"));
}

#[test]
fn rejected_only_mixed_and_jest_contracts() {
    // test/contracts/cli/checks-cases.ts
    let unit = r#"{"name":"unit","runner":"vitest","tests":["test/unit/**"],"at":"edit"}"#;
    let bad = r#"{"name":"e2e","runner":"vitest","tests":["test/e2e/**"],"at":"on-demand"}"#;
    let py = r#"{"name":"py","runner":"pytest","project":"nope","at":"stop"}"#;
    let jest = r#"{"name":"unit-jest","runner":"jest","tests":["jest/**"],"at":"edit"}"#;
    let only = checks(&format!(r#"{{"checks":[{bad},7]}}"#));
    assert!(only.starts_with("Squeal accepted no check") && only.contains("\ntests\n"));
    let mixed = checks(&format!(r#"{{"checks":[{unit},{bad},{py}]}}"#));
    assert!(mixed.contains("names no pytest project") && mixed.contains("\nunit\n"));
    let hint = checks(&format!(r#"{{"checks":[{unit},{jest}]}}"#));
    assert!(hint.contains(
        "top-level \"jest\" project list, not \"checks[].runner\"; group \"unit-jest\" is left out"
    ));
    assert!(!hint.contains(", got"));
}

#[test]
fn defaults_and_unusable_files() {
    let absent = compare(&repo(), None, &[], 0);
    assert_eq!(absent, checks("{}"));
    assert_eq!(
        absent,
        checks(r#"{"checks":[],"checksX":1,"runner":{"timeoutMs":"checks"}}"#)
    );
    for input in ["", "[1]", r#"{"checks":[{"name":"private-value""#] {
        let out = checks(input);
        assert!(out.starts_with("Squeal cannot use") && !out.contains("private-value"));
    }
}

#[test]
fn rejected_values_are_not_echoed() {
    for input in [
        r#"{"checks":{"token":"private-value"}}"#,
        r#"{"checks":[{"name":"unit","runner":"vitest","at":"edit","colour":"private-value"},{"name":"bad","runner":"mocha","at":"edit"},[{"token":"private-value"}]]}"#,
    ] {
        let out = checks(input);
        assert!(
            out.contains("Rejected in") && !out.contains("private-value") && !out.contains("Jest")
        );
    }
}

#[test]
fn moments_defaults_and_exclusions() {
    let text = checks(
        r#"{
        "checks":[
          {"name":"unit","runner":"vitest","at":"edit","tests":["unit/**"]},
          {"name":"api","runner":"vitest","at":"pause","after":["unit"]},
          {"name":"end","runner":"nodeTest","project":"js","at":"stop"},
          {"name":"ci","runner":"pytest","at":"commit"},
          {"name":"browser","runner":"vitest","at":"manual","description":"Browser tests."}],
        "nodeTest":[{"name":"js","include":["*.js"],"slow":true}],
        "pytest":[{"name":"py","include":["*.py"],"slow":true}],
        "slow":{"include":["slow/**"]},"stop":{"requireSlowSuite":true},
        "vitest":{"exclude":["excluded/**"]}
    }"#,
    );
    assert!(
        !text.contains("Rejected") && !text.contains("excluded/**"),
        "{text}"
    );
    for fact in [
        "Starts after: unit",
        "Stop waits for it",
        "at Stop:",
        "when you commit:",
        "Before a pull request:",
        "Description: Browser tests.",
        "pytest entry \"py\"",
    ] {
        assert!(text.contains(fact), "{text}");
    }
    let exclusions = checks(r#"{"vitest":{"exclude":["a","b","c","d","e"]}}"#);
    assert!(exclusions.contains("2 more globs"));
}

#[test]
fn gate_facts() {
    for (config, reason) in [
        (r#"{"coverage":{"enabled":false}}"#, "coverage"),
        (
            r#"{"coverage":{"enabled":false},"complexity":{"enabled":false}}"#,
            "coverage",
        ),
        (r#"{"complexity":{"enabled":false}}"#, "complexity"),
    ] {
        assert!(checks(config).contains(&format!("{reason} is off")));
    }
}

#[test]
fn lint_ownership_and_disabled_reasons() {
    for (config, fact) in [
        (
            r#"{"checks":[{"name":"style","lint":["eslint"],"at":"edit"}]}"#,
            "lint is off",
        ),
        (
            r#"{"lint":{"enabled":true,"tools":[]},"checks":[{"name":"style","lint":true,"at":"edit"}]}"#,
            "lint.tools is empty",
        ),
        (
            r#"{"lint":{"enabled":true},"checks":[{"name":"all","lint":true,"at":"commit"},{"name":"style","lint":["oxlint"],"at":"manual"}]}"#,
            "a check above it owns each",
        ),
        (
            r#"{"lint":{"enabled":true},"checks":[{"name":"lint","lint":["eslint"],"at":"manual"}]}"#,
            "on the edited file\n  Findings:",
        ),
    ] {
        assert!(checks(config).contains(fact));
    }
}

#[test]
fn lint_installation_is_a_manifest_probe() {
    let dir = repo();
    let config = r#"{"lint":{"enabled":true}}"#;
    assert!(compare(&dir, Some(config), &[], 0).contains("eslint and oxlint"));
    for tool in ["oxlint", "eslint"] {
        let package = dir.path().join("node_modules").join(tool);
        fs::create_dir_all(&package).unwrap();
        fs::write(package.join("package.json"), "not loaded").unwrap();
        let text = compare(&dir, Some(config), &[], 0);
        if tool == "oxlint" {
            assert!(text.contains("oxlint (eslint not installed)"));
            let group = r#"{"lint":{"enabled":true},"checks":[{"name":"style","lint":true,"at":"commit"}]}"#;
            assert!(compare(&dir, Some(group), &[], 0).contains("oxlint (eslint not installed)"));
        } else {
            assert!(text.contains("eslint and oxlint"));
        }
    }
}

#[test]
fn harness_command_and_detected_vitest() {
    let dir = repo();
    fs::write(dir.path().join("vitest.config.ts"), "not loaded").unwrap();
    let config = r#"{"pytest":[{"name":"py","include":["*.py"]}],"vitest":{"exclude":["test/e2e/**"]},"coverage":{"enabled":false}}"#;
    let env = [
        ("CODEX_SESSION_ID", "test"),
        ("PLUGIN_ROOT", "/tmp/a plugin"),
    ];
    let out = compare_with(&dir, Some(config), &[], 0, &env);
    assert!(out.contains("a plugin/dist/cli/squeal.mjs") && out.contains("test/e2e/**"));
}
