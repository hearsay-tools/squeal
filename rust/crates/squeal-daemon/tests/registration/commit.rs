use crate::{common::git, engine::*};
use rusqlite::OptionalExtension;
use squeal_json::Value;

fn reports(repo: &Repo) -> Option<Value> {
    repo.read(|tx| {
        tx.query_row(
            "SELECT value FROM meta WHERE key LIKE 'commit-reports:%'",
            [],
            |r| r.get::<_, String>(0),
        )
        .optional()
    })
    .map(|s| squeal_json::parse(&s).unwrap())
}

#[test]
#[ignore = "requires paired Node executables"]
fn commit_even_without_checks_and_amend_and_revisit() {
    let repo = Repo::live(journal::PASS, false);
    let pool = owners(&repo);
    let owner = pool.start(settings(&repo.root)).unwrap();
    owner.refresh(false, end()).unwrap();
    assert!(reports(&repo).is_none());
    git(
        &repo.root,
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "--allow-empty",
            "-qm",
            "second",
        ],
    );
    owner.refresh(false, end()).unwrap();
    let first = reports(&repo).expect("report before refresh replies");
    assert_eq!(first["reports"].as_array().unwrap().len(), 1);
    let entry = &first["reports"].as_array().unwrap()[0];
    assert_eq!(entry["commit"], first["seen"]);
    assert_eq!(entry["tests"]["files"], Value::Int(1));
    git(
        &repo.root,
        &["commit", "--amend", "--allow-empty", "-qm", "amend"],
    );
    owner.refresh(false, end()).unwrap();
    let second = reports(&repo).unwrap();
    assert_ne!(second["seen"], first["seen"]);
    assert_eq!(
        second["reports"].as_array().unwrap()[0]["from"],
        first["seen"]
    );
    git(
        &repo.root,
        &[
            "checkout",
            "-q",
            "--detach",
            first["seen"].as_str().unwrap(),
        ],
    );
    owner.refresh(false, end()).unwrap();
    let back = reports(&repo).unwrap();
    assert_eq!(back["reports"].as_array().unwrap().len(), 2);
    assert_eq!(&back["reports"].as_array().unwrap()[0], entry);
    owner.retire(end()).unwrap();
}

use std::fs;
fn latest(repo: &Repo) -> Value {
    reports(repo).unwrap()["reports"][0].clone()
}
fn groups(lint: bool) -> Repo {
    let repo = Repo::live(journal::PASS, false);
    let config = repo.root.join("squeal.config.json");
    let text=fs::read_to_string(&config).unwrap().replacen('{',&format!(r#"{{"checks":[{{"name":"suite","runner":"nodeTest","at":"commit"}},{{"name":"style","lint":true,"at":"commit"}}],"lint":{{"enabled":{lint},"tools":["oxlint"],"include":["*.js"]}},"#),1);
    fs::write(config, text).unwrap();
    if lint {
        let package =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/oxlint");
        std::os::unix::fs::symlink(
            package.canonicalize().unwrap(),
            repo.root.join("node_modules/oxlint"),
        )
        .unwrap();
        fs::write(repo.root.join("package.json"), "{}").unwrap();
        fs::write(
            repo.root.join(".oxlintrc.json"),
            r#"{"rules":{"no-debugger":"error"}}"#,
        )
        .unwrap();
    }
    git(&repo.root, &["add", "."]);
    git(&repo.root, &["commit", "-qm", "policy"]);
    repo
}

#[test]
#[ignore = "requires paired Node executables"]
fn partial_untracked_and_deleted_test_files_are_named_not_run() {
    let repo = groups(false);
    let root = &repo.root;
    let pool = owners(&repo);
    let owner = pool.start(settings(root)).unwrap();
    owner.refresh(true, end()).unwrap();
    let test = root.join("x.test.mjs");
    fs::write(&test, format!("{}\n// staged", journal::PASS)).unwrap();
    git(root, &["add", "x.test.mjs"]);
    fs::write(&test, format!("{}\n// unstaged", journal::PASS)).unwrap();
    fs::write(root.join("other.test.mjs"), journal::PASS).unwrap();
    git(root, &["commit", "-qm", "partial"]);
    owner.refresh(true, end()).unwrap();
    let first = latest(&repo);
    let tests = &first["tests"];
    assert_eq!(tests["notDetermined"], 2, "{first:?}");
    assert_eq!(tests["untracked"], 1);
    assert_eq!(tests["running"], 0);
    let named = tests["notDeterminedFiles"].as_array().unwrap();
    assert_eq!(named.len(), 2);
    for file in named {
        assert_eq!(file["through"][0], file["path"]);
    }
    fs::remove_file(test).unwrap();
    git(root, &["commit", "--allow-empty", "-qm", "deleted on disk"]);
    owner.refresh(true, end()).unwrap();
    let next = latest(&repo);
    assert_eq!(
        next["tests"]["notDeterminedFiles"][0]["deleted"],
        Value::Bool(true),
        "{next:?}"
    );
    owner.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn commit_releases_changed_keys_and_lint_then_updates_only_once() {
    let repo = groups(true);
    let root = &repo.root;
    fs::write(root.join("case.js"), "debugger;").unwrap();
    fs::write(root.join("x.test.mjs"), BLOCK).unwrap();
    let (pool, _) = single_slot(&repo);
    let owner = pool.start(settings(root)).unwrap();
    owner.refresh(false, end()).unwrap();
    wait(|| owner.last().unwrap().analysis[1].revision == Some(0));
    assert!(!owner.temp().join("starts").exists());
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "release"]);
    owner.refresh(false, end()).unwrap();
    let first = latest(&repo);
    assert_eq!(first["tests"]["running"], 1, "{first:?}");
    assert_eq!(first["waiting"]["tests"][0]["path"], "x.test.mjs");
    assert_eq!(first["waiting"]["lint"][0]["path"], "case.js", "{first:?}");
    wait(|| owner.temp().join("starts").exists());
    fs::write(owner.temp().join("go"), "").unwrap();
    wait(|| latest(&repo)["updated"] == Value::Bool(true));
    let updated = latest(&repo);
    assert_eq!(updated["tests"]["failures"], 1, "{updated:?}");
    assert_eq!(updated["lint"]["findings"], 1, "{updated:?}");
    assert!(updated.get("waiting").is_none());
    owner.refresh(false, end()).unwrap();
    assert_eq!(latest(&repo), updated);
    assert_eq!(
        fs::read_to_string(owner.temp().join("starts")).unwrap(),
        "x"
    );
    owner.retire(end()).unwrap();
}
