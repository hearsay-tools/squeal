//! Row 032-439: `squeal run lint --wait` with the default `lint.tools`
//! (ESLint and oxlint) has a verdict while one tool lints and the other is not
//! installed (spec 017 D11, Policy). A tool that is missing with no rows,
//! while another lints, is not a provider failure. No tool installed, a
//! removed tool that still has rows, and a present tool that fails stay
//! without a verdict (exit 3).
use super::*;
use std::path::Path;

const DEFAULT: &str = r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"lint":{"enabled":true},"coverage":{"enabled":false}}"#;
const RULES: &str = "export default [{rules:{'no-debugger':'error'}}];";
const WAIT: [&str; 4] = ["run", "lint", "--wait", "20000"];

/// The repository's own install of `name`, or `None` without `pnpm install`.
fn package(name: &str) -> Option<std::path::PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../node_modules")
        .join(name);
    path.exists().then(|| path.canonicalize().unwrap())
}
fn link(r: &Repo, name: &str, target: &Path) {
    std::os::unix::fs::symlink(target, r.root.join("node_modules").join(name)).unwrap();
}
fn project(r: &Repo, config: &str) {
    r.put(".gitignore", "node_modules\n");
    r.put("package.json", "{}");
    r.put("eslint.config.mjs", config);
    r.put("squeal.config.json", DEFAULT);
}

#[test]
fn default_group_answers_while_the_other_tool_is_not_installed() {
    let Some(eslint) = package("eslint") else {
        return;
    };
    let r = Repo::new();
    link(&r, "eslint", &eslint);
    project(&r, RULES);
    r.put("bad.js", "debugger;");
    let found = r.cli(&WAIT, 1);
    assert!(
        found.contains("Group lint completed: lint findings in 1 of"),
        "{found}"
    );
    // Nothing is pending on the second request; the verdict still holds.
    let again = r.cli(&WAIT, 1);
    assert!(again.contains("none is pending"), "{again}");
    assert!(
        again.contains("Group lint completed: lint findings in 1 of"),
        "{again}"
    );
    r.put("bad.js", "export default 1;");
    let clean = r.cli(&WAIT, 0);
    assert!(
        clean.contains("Group lint completed: no lint findings in"),
        "{clean}"
    );
}

#[test]
fn no_installed_tool_has_no_verdict() {
    let r = Repo::new();
    project(&r, RULES);
    r.put("bad.js", "debugger;");
    let none = r.cli(&WAIT, 3);
    assert!(none.contains("Group lint has no verdict"), "{none}");
}

#[test]
fn a_failing_installed_tool_has_no_verdict() {
    let Some(eslint) = package("eslint") else {
        return;
    };
    let r = Repo::new();
    link(&r, "eslint", &eslint);
    project(&r, "throw new Error('the config does not load');");
    r.put("bad.js", "debugger;");
    let broken = r.cli(&WAIT, 3);
    assert!(broken.contains("Group lint has no verdict"), "{broken}");
}

#[test]
fn a_removed_tool_with_rows_has_no_verdict() {
    let (Some(eslint), Some(oxlint)) = (package("eslint"), package("oxlint")) else {
        return;
    };
    let r = Repo::new();
    link(&r, "eslint", &eslint);
    link(&r, "oxlint", &oxlint);
    project(&r, RULES);
    r.put(".oxlintrc.json", r#"{"rules":{"no-debugger":"error"}}"#);
    r.put("bad.js", "debugger;");
    let both = r.cli(&WAIT, 1);
    assert!(both.contains("Group lint completed"), "{both}");
    // oxlint goes away with its rows still stored; a fresh daemon finds it
    // missing. Its old results must not pass for current ones.
    r.stop();
    std::fs::remove_file(r.root.join("node_modules/oxlint")).unwrap();
    let removed = r.cli(&WAIT, 3);
    assert!(removed.contains("Group lint has no verdict"), "{removed}");
}

#[test]
fn a_tool_installed_later_lints_before_the_next_verdict() {
    let (Some(eslint), Some(oxlint)) = (package("eslint"), package("oxlint")) else {
        return;
    };
    let r = Repo::new();
    link(&r, "eslint", &eslint);
    // ESLint passes the file; only oxlint's rule finds it.
    project(&r, "export default [{rules:{'no-debugger':'off'}}];");
    r.put(".oxlintrc.json", r#"{"rules":{"no-debugger":"error"}}"#);
    r.put("bad.js", "debugger;");
    let clean = r.cli(&WAIT, 0);
    assert!(
        clean.contains("Group lint completed: no lint findings in"),
        "{clean}"
    );
    // The pass that answered acknowledged its changes. Installing oxlint is
    // a manifest edit the next pass still sees; ESLint's clean result alone
    // is no verdict for it.
    link(&r, "oxlint", &oxlint);
    r.put("node_modules/.package-lock.json", "{}");
    r.put("package.json", r#"{"devDependencies":{"oxlint":"*"}}"#);
    let found = r.cli(&WAIT, 1);
    assert!(
        found.contains("Group lint completed: lint findings in 1 of"),
        "{found}"
    );
}
