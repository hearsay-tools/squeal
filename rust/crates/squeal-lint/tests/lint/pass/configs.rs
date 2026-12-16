use super::*;
use std::{os::unix::fs::symlink, process::Command};

const CONFIG_PATH: &str = ".oxlintrc.json";
const PARENT: &str = r#"{"extends":["../rules.json"]}"#;
const LOCAL: &str = r#"{"extends":["rules.json"]}"#;
const ON: &str = r#"{"rules":{"no-debugger":"error"}}"#;
const OFF: &str = r#"{"rules":{"no-debugger":"off"}}"#;

fn state(db: &SharedLintStore, id: &str) -> LintOutcome {
    db.lock()
        .unwrap()
        .states(id, Default::default())
        .unwrap()
        .remove(0)
        .outcome
}

#[test]
fn parent_extends() {
    two_roots(Some(PARENT));
}
#[test]
fn linked_config() {
    two_roots(None);
}
#[test]
fn regular_extends() {
    two_roots(Some(LOCAL));
}

fn two_roots(config: Option<&str>) {
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/oxlint");
    if !package.exists() {
        eprintln!("requires pnpm install");
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    let db = store(temp.path());
    let mut results = Vec::new();
    let major = node_major();
    for (id, rules) in [("a", OFF), ("b", ON)] {
        let root = temp.path().join(id);
        fs::create_dir_all(root.join("node_modules")).unwrap();
        symlink(
            package.canonicalize().unwrap(),
            root.join("node_modules/oxlint"),
        )
        .unwrap();
        fs::write(root.join("a.js"), "debugger;").unwrap();
        let mut files = vec!["a.js"];
        if config == Some(PARENT) {
            fs::write(temp.path().join("rules.json"), rules).unwrap();
        } else {
            fs::write(root.join("rules.json"), rules).unwrap();
            files.push("rules.json");
        }
        if let Some(text) = config {
            fs::write(root.join(CONFIG_PATH), text).unwrap();
            files.push(CONFIG_PATH);
        } else {
            symlink("rules.json", root.join(CONFIG_PATH)).unwrap();
        }
        assert_direct(&root, "a.js", id == "b");
        let mut rev = revision(&root, 0, &files, "a.js");
        if config.is_none() {
            rev.files.push((
                CONFIG_PATH.into(),
                blob_hash(b"rules.json", ObjectFormat::Sha1),
            ));
        }
        let mut pass = LintPass::new(
            LintPassOptions::new(&root, id, LintTool::Oxlint, ObjectFormat::Sha1, major),
            db.clone(),
            OxlintProvider::new(OxlintOptions::new(
                &root,
                "node",
                std::env::vars_os().collect(),
                std::env::temp_dir(),
            )),
        );
        let report = pass.run(&rev, &policy()).unwrap();
        results.push((report.hits, report.linted, state(&db, id)));
        if config != Some(LOCAL) {
            assert_empty(&db);
        }
        if id == "b" && config != Some(LOCAL) {
            fs::remove_file(root.join(CONFIG_PATH)).unwrap();
            fs::write(root.join(CONFIG_PATH), ON).unwrap();
            let files = ["a.js", CONFIG_PATH];
            let report = pass
                .run(&revision(&root, 1, &files, CONFIG_PATH), &policy())
                .unwrap();
            assert_eq!(
                (report.hits, report.linted, state(&db, id)),
                (0, 1, LintOutcome::Fail)
            );
            fs::write(root.join("a.js"), "export const a = 1;").unwrap();
            pass.run(&revision(&root, 2, &files, "a.js"), &policy())
                .unwrap();
            assert_eq!(state(&db, id), LintOutcome::Pass);
        }
    }
    if config == Some(LOCAL) {
        assert_eq!(
            results,
            [(0, 1, LintOutcome::Pass), (0, 1, LintOutcome::Fail)]
        );
    } else {
        assert_eq!(results, [(0, 0, LintOutcome::Unknown); 2]);
    }
}

fn assert_empty(db: &SharedLintStore) {
    assert_eq!(rows(db), 0);
}

fn rows(db: &SharedLintStore) -> i64 {
    db.lock()
        .unwrap()
        .connection()
        .query_row("SELECT count(*) FROM results", [], |r| r.get::<_, i64>(0))
        .unwrap()
}

#[test]
fn a_config_swapped_during_oxlint_cannot_publish() {
    for input in [CONFIG_PATH, "rules.json"] {
        swap_config(input);
    }
}

fn swap_config(input: &str) {
    let Some(dir) = fixture("oxlint") else { return };
    let root = dir.path();
    let scratch = tempfile::tempdir().unwrap();
    let db = store(scratch.path());
    fs::write(root.join("a.js"), "debugger;").unwrap();
    fs::write(root.join(CONFIG_PATH), LOCAL).unwrap();
    fs::write(root.join("rules.json"), OFF).unwrap();
    let wrapper = super::super::oxlint::script(
        root,
        &format!(
            r#"
        if [ "$2" = --format ]; then
            node "$@"
            status=$?
            mv {input} original
            ln -s original {input}
            exit $status
        fi
        exec node "$@""#
        ),
    );
    let mut pass = LintPass::new(
        LintPassOptions::new(root, "w", LintTool::Oxlint, ObjectFormat::Sha1, 26),
        db.clone(),
        OxlintProvider::new(OxlintOptions::new(
            root,
            wrapper,
            std::env::vars_os().collect(),
            std::env::temp_dir(),
        )),
    );
    let rev = revision(root, 0, &["a.js", CONFIG_PATH], "a.js");
    pass.run(&rev, &policy()).unwrap();
    assert!(root.join(input).is_symlink());
    assert_empty(&db);
    assert_eq!(state(&db, "w"), LintOutcome::Unknown);
}

#[test]
fn unprovable_config_never_starts_oxlint() {
    let Some(dir) = fixture("oxlint") else { return };
    let root = dir.path();
    let scratch = tempfile::tempdir().unwrap();
    let db = store(scratch.path());
    fs::write(root.join("a.js"), "debugger;").unwrap();
    fs::create_dir(root.join("directory")).unwrap();
    symlink("missing", root.join("dangling")).unwrap();
    let wrapper = super::super::oxlint::script(root, "touch invoked; exit 2");
    let mut pass = LintPass::new(
        LintPassOptions::new(root, "w", LintTool::Oxlint, ObjectFormat::Sha1, 26),
        db.clone(),
        OxlintProvider::new(OxlintOptions::new(
            root,
            wrapper,
            std::env::vars_os().collect(),
            std::env::temp_dir(),
        )),
    );
    for (n, config) in [
        PARENT,
        LOCAL,
        r#"{"extends":["directory"]}"#,
        r#"{"extends":["dangling"]}"#,
        r#"{"extends":[null]}"#,
        "{bad",
    ]
    .into_iter()
    .enumerate()
    {
        fs::write(root.join(CONFIG_PATH), config).unwrap();
        let rev = revision(root, n as i64, &["a.js", CONFIG_PATH], CONFIG_PATH);
        let r = pass.run(&rev, &policy()).unwrap();
        assert!(!root.join("invoked").exists(), "{config}");
        assert_eq!(
            (r.hits, r.linted, state(&db, "w")),
            (0, 0, LintOutcome::Unknown)
        );
    }
    assert_empty(&db);
}

#[test]
fn linked_eslint_config_must_not_load() {
    let Some(dir) = fixture("eslint") else { return };
    let root = dir.path();
    let scratch = tempfile::tempdir().unwrap();
    let db = store(scratch.path());
    fs::write(root.join("a.js"), "debugger;").unwrap();
    fs::write(
        root.join("real.mjs"),
        format!("import {{writeFileSync}} from 'node:fs'; writeFileSync('called',''); {CONFIG}"),
    )
    .unwrap();
    symlink("real.mjs", root.join("eslint.config.mjs")).unwrap();
    let mut pass = LintPass::new(
        LintPassOptions::new(root, "w", LintTool::Eslint, ObjectFormat::Sha1, 26),
        db.clone(),
        EslintProvider::new(options(root)),
    );
    let rev = revision(root, 0, &["a.js"], "a.js");
    let r = pass.run(&rev, &policy()).unwrap();
    assert!(!root.join("called").exists());
    assert_eq!(
        (r.hits, r.linted, state(&db, "w")),
        (0, 0, LintOutcome::Unknown)
    );
    assert_empty(&db);
}

mod flat;
mod nested;

fn node_major() -> i64 {
    let major = Command::new("node")
        .arg("-p")
        .arg("process.versions.node.split('.')[0]")
        .output()
        .unwrap();
    String::from_utf8(major.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

fn assert_direct(root: &Path, file: &str, fails: bool) {
    let direct = Command::new("node")
        .arg("node_modules/oxlint/bin/oxlint")
        .args(["--format", "json", "--threads", "1", "--", file])
        .current_dir(root)
        .output()
        .unwrap();
    assert_eq!(direct.status.code(), Some(i32::from(fails)), "{direct:?}");
    assert_eq!(
        String::from_utf8_lossy(&direct.stdout).contains("eslint(no-debugger)"),
        fails
    );
}

#[test]
fn nested_link_at_publication() {
    nested::race("--format", true);
}
#[test]
fn nested_copy_at_publication() {
    nested::race("--format", false);
}
#[test]
fn nested_link_at_lookup() {
    nested::race("--debug", true);
}
#[test]
fn nested_copy_at_lookup() {
    nested::race("--debug", false);
}
