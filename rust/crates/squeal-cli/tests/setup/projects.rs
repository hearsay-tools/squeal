use super::{Repo, Value, parse};
use std::os::unix::fs::symlink;

#[test]
fn seeds_pytest_and_uninstalled_jest_but_respects_an_explicit_opt_out() {
    let r = Repo::new();
    r.put("pytest.ini", "[pytest]\ntestpaths = tests\n");
    r.put("tests/test_example.py", "");
    r.put("web/jest.config.cjs", "module.exports = {};\n");
    r.git(&["add", "."]);
    let plan = r.plan();
    let runners = &plan["runners"];
    assert_eq!(runners["pytest"][0]["source"], "seed");
    assert_eq!(runners["jest"][0]["name"], "web");
    assert!(
        runners["jest"][0]["notes"][0]
            .as_str()
            .unwrap()
            .contains("jest is not installed yet")
    );
    assert_eq!(plan["warmup"]["testFiles"], 1);
    r.run(&["setup", "--yes", "--no-warmup"], 0);
    let config = parse(&r.read("squeal.config.json")).unwrap();
    assert_eq!(config["pytest"][0]["include"][0], "tests/**/test_*.py");
    assert_eq!(config["jest"][0]["config"], "web/jest.config.cjs");
    r.put("squeal.config.json", r#"{"pytest":[],"jest":[]}"#);
    r.run(&["setup", "--yes", "--no-warmup"], 0);
    assert_eq!(r.read("squeal.config.json"), r#"{"pytest":[],"jest":[]}"#);
}

#[test]
fn installed_jest_counts_each_inline_project_but_each_distinct_path_only_once() {
    // The Rust CI job doesn't require Node. Use just its executable when present,
    // never any harness on the inherited path. No network or external packages.
    let Some(node) = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|dir| dir.join("node"))
        .find(|path| path.is_absolute() && path.is_file())
    else {
        return;
    };
    let r = Repo::new();
    let bin = r.0.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    symlink(node, bin.join("node")).unwrap();
    r.put(
        "jest.config.js",
        "module.exports = {projects:[{displayName:'unit'},{}]};",
    );
    r.put("src/shared.test.js", "");
    r.git(&["add", "."]);
    for name in [
        "jest",
        "jest-cli",
        "jest-config",
        "@jest/core",
        "jest-runtime",
        "jest-util",
    ] {
        r.put(
            &format!("node_modules/{name}/package.json"),
            r#"{"version":"30.1.0","bin":"jest.js"}"#,
        );
    }
    r.put(
        "node_modules/jest-util/index.js",
        "exports.globsToMatcher = () => file => file.endsWith('.test.js');",
    );
    r.put(
        "node_modules/jest-config/index.js",
        r#"
exports.readInitialOptions = async path => ({config: require(path)});
exports.readConfig = async (_, path) => {
    const config = typeof path === 'string' ? require(path) : path;
    return {projectConfig: {displayName: config.displayName, roots:[process.cwd()],
        moduleFileExtensions:['js'], testMatch:['**/*.test.js'], testPathIgnorePatterns:[]},
        globalConfig: {projects: config.projects}};
};"#,
    );
    let out = r
        .command(env!("CARGO_BIN_EXE_squeal"))
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .args(["setup", "--plan", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let plan = parse(&String::from_utf8(out.stdout).unwrap()).unwrap();
    let projects = &plan["runners"]["jest"];
    assert_eq!(projects[0]["project"], "#1");
    assert_eq!(projects[1]["name"], "unit");
    assert_eq!(projects[1]["testFiles"], 1);
    assert_eq!(plan["warmup"]["testFiles"], 2);
    assert_eq!(plan["warmup"]["paths"], 1);
}

/// #381: a root Vite config that only builds the client starts no Vitest, so the one file is
/// counted for `node:test` alone.
#[test]
fn a_vite_build_config_beside_node_test_counts_each_file_once() {
    let repo = Repo::new();
    repo.put("package.json", r#"{"type":"module","private":true}"#);
    repo.put("vite.config.ts", "export default {};\n");
    repo.put(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"unit","include":["test/*.test.mjs"]}]}"#,
    );
    repo.put("test/example.test.mjs", "import 'node:test';\n");
    repo.git(&["add", "."]);
    let plan = repo.plan();
    assert_eq!(plan["runners"]["vitest"], Value::Bool(false));
    assert_eq!(plan["warmup"]["testFiles"], 1);
    assert_eq!(plan["warmup"]["paths"], 1);
}

#[test]
fn warmup_jest_skips_setup_run_before_dependencies_are_installed() {
    let r = Repo::new();
    r.put("jest.config.cjs", "module.exports = {};\n");
    r.git(&["add", "."]);
    let out = r.run(&["setup", "--yes"], 0);
    assert!(r.read("squeal.config.json").contains("jest.config.cjs"));
    assert!(out.contains(
        "squeal setup: skipped warm-up: install the repository's dependencies first, then run squeal warmup"
    ));
    assert!(!out.contains("Squeal daemon spawned"));
}

#[test]
fn warmup_jest_and_pytest_advises_both_commands_without_a_verdict() {
    let r = Repo::new();
    r.put(
        "squeal.config.json",
        r#"{"jest":[{"name":"web","config":"jest.config.cjs"}],"pytest":[{"name":"py","include":["test_*.py"]}]}"#,
    );
    // Prevent daemon startup without recording a failed runner.
    r.put(".git/squeal", "");
    let out = r.run(&["warmup"], 3);
    assert!(
        out.contains("run squeal warmup again, or `pytest` and `npx jest`."),
        "{out}"
    );
}

fn assert_jest_warmup_attempted(r: &Repo) {
    // Stop at daemon startup: the decision to warm up needs no real runner.
    r.put(".git/squeal", "");
    let out = r.run(&["setup", "--yes"], 3);
    assert!(out.contains("squeal warmup: no verdict"), "{out}");
    assert!(!out.contains("skipped warm-up"), "{out}");
}

#[test]
fn warmup_jest_uses_the_install_beside_a_nested_config() {
    let r = Repo::new();
    r.put("web/package.json", r#"{"devDependencies":{"jest":"30"}}"#);
    r.put("web/jest.config.cjs", "module.exports = {};\n");
    r.put("web/a.test.js", "test('a', () => {});\n");
    r.git(&["add", "."]);
    r.put(
        "web/node_modules/jest/package.json",
        r#"{"version":"30.0.0"}"#,
    );
    assert_jest_warmup_attempted(&r);
}

#[test]
fn warmup_jest_one_install_above_a_project_cwd_is_enough() {
    let r = Repo::new();
    r.put(
        "squeal.config.json",
        r#"{"jest":[
            {"name":"missing","config":"missing/jest.config.cjs"},
            {"name":"web","config":"jest.config.cjs","cwd":"packages/web"}
        ]}"#,
    );
    r.put("missing/jest.config.cjs", "module.exports = {};\n");
    r.put("jest.config.cjs", "module.exports = {};\n");
    r.put("packages/web/a.test.js", "test('a', () => {});\n");
    r.git(&["add", "."]);
    r.put(
        "packages/node_modules/jest/package.json",
        r#"{"version":"30.0.0"}"#,
    );
    assert_jest_warmup_attempted(&r);
}
