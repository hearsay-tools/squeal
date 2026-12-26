mod blobs;
mod lint;
mod ordering;

use crate::{common::git, engine::*};
use rusqlite::OptionalExtension;
use squeal_json::Value;
use std::fs;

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
    let first = published(&repo);
    assert_eq!(first["reports"].as_array().unwrap().len(), 1);
    let entry = &first["reports"].as_array().unwrap()[0];
    assert_eq!(entry["commit"], first["seen"]);
    assert_eq!(entry["tests"]["files"], Value::Int(1));
    git(
        &repo.root,
        &["commit", "--amend", "--allow-empty", "-qm", "amend"],
    );
    owner.refresh(false, end()).unwrap();
    let second = published(&repo);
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
    let back = published(&repo);
    assert_eq!(back["reports"].as_array().unwrap().len(), 2);
    assert_eq!(&back["reports"].as_array().unwrap()[0], entry);
    owner.retire(end()).unwrap();
}

fn published(repo: &Repo) -> Value {
    let head = squeal_presence::read_git_head(&repo.root).unwrap().unwrap();
    wait(|| reports(repo).is_some_and(|row| row["seen"] == head.as_str()));
    reports(repo).unwrap()
}
fn latest(repo: &Repo) -> Value {
    published(repo)["reports"][0].clone()
}
fn groups(lint: bool) -> Repo {
    let repo = Repo::live(journal::PASS, false);
    let config = repo.root.join("squeal.config.json");
    let prefix = format!(
        r#"{{
        "checks":[{{"name":"suite","runner":"nodeTest","at":"commit"}},
                  {{"name":"style","lint":true,"at":"commit"}}],
        "lint":{{"enabled":{lint},"tools":["oxlint"],"include":["*.js"]}},"#
    );
    let text = fs::read_to_string(&config)
        .unwrap()
        .replacen('{', &prefix, 1);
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

#[test]
#[ignore = "requires paired Node executables"]
fn unborn_then_first_commit_and_head_move_record() {
    let repo = Repo::live(journal::PASS, false);
    let root = &repo.root;
    git(root, &["checkout", "-q", "--orphan", "unborn"]);
    let pool = owners(&repo);
    let owner = pool.start(settings(root)).unwrap();
    owner.refresh(false, end()).unwrap();
    assert!(reports(&repo).is_none());
    git(root, &["commit", "-qm", "initial"]);
    owner.refresh(false, end()).unwrap();
    let first = latest(&repo);
    assert!(first.get("from").is_none());
    let recorded = repo.read(|tx| {
        tx.query_row(
            "SELECT value FROM meta WHERE key LIKE 'head-move.%'",
            [],
            |r| r.get::<_, String>(0),
        )
    });
    let moved = squeal_json::parse(&recorded).unwrap();
    assert_eq!(moved["head"], first["commit"]);
    assert_eq!(moved["revision"], first["revision"]);
    assert_eq!(moved["dirty"], Value::Bool(false));
    owner.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_paused_rebase_reports_only_its_final_head() {
    let repo = Repo::live(journal::PASS, false);
    let root = &repo.root;
    git(root, &["checkout", "-qb", "upstream"]);
    git(root, &["commit", "--allow-empty", "-qm", "onto"]);
    git(root, &["checkout", "-qb", "topic", "HEAD~"]);
    for name in ["one", "two"] {
        fs::write(root.join(name), name).unwrap();
        git(root, &["add", name]);
        git(root, &["commit", "-qm", name]);
    }
    let pool = owners(&repo);
    let owner = pool.start(settings(root)).unwrap();
    owner.refresh(false, end()).unwrap();
    let head = || squeal_presence::read_git_head(root).unwrap().unwrap();
    let from = head();
    git(
        root,
        &[
            "-c",
            r#"sequence.editor=perl -i -pe '$_ .= "break\n" if $. == 1'"#,
            "rebase",
            "-i",
            "upstream",
        ],
    );
    assert_ne!(from, head());
    owner.refresh(false, end()).unwrap();
    assert!(reports(&repo).is_none(), "intermediate HEAD");
    git(root, &["rebase", "--continue"]);
    owner.refresh(false, end()).unwrap();
    assert_eq!(published(&repo)["reports"].as_array().unwrap().len(), 1);
    assert_eq!(latest(&repo)["from"], from.as_str());
    assert_eq!(latest(&repo)["commit"], head().as_str());
    owner.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn later_commit_joins_an_asked_key_without_repeating_the_run() {
    let repo = groups(false);
    let root = &repo.root;
    fs::write(root.join("x.test.mjs"), BLOCK).unwrap();
    let (pool, capacity) = single_slot(&repo);
    let lease = capacity.try_backlog(0).unwrap();
    let owner = pool.start(settings(root)).unwrap();
    owner.refresh(false, end()).unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "release"]);
    owner.refresh(false, end()).unwrap();
    assert!(!owner.temp().join("starts").exists());
    assert_eq!(latest(&repo)["tests"]["running"], 1);
    git(root, &["commit", "--allow-empty", "-qm", "join"]);
    owner.refresh(false, end()).unwrap();
    let both = published(&repo);
    assert!(both["reports"][1].get("waiting").is_none());
    assert_eq!(both["reports"][0]["tests"]["running"], 1, "{both:?}");
    drop(lease);
    fs::write(owner.temp().join("go"), "").unwrap();
    wait(|| latest(&repo)["updated"] == Value::Bool(true));
    assert_eq!(
        fs::read_to_string(owner.temp().join("starts")).unwrap(),
        "x"
    );
    owner.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn stores_only_the_twenty_most_recent_reports() {
    let repo = Repo::live(journal::PASS, false);
    let pool = owners(&repo);
    let owner = pool.start(settings(&repo.root)).unwrap();
    owner.refresh(false, end()).unwrap();
    let mut commits = vec![];
    for _ in 0..21 {
        git(&repo.root, &["commit", "--allow-empty", "-qm", "next"]);
        commits.push(squeal_presence::read_git_head(&repo.root).unwrap().unwrap());
        owner.refresh(false, end()).unwrap();
        published(&repo);
    }
    let row = published(&repo);
    let kept: Vec<_> = row["reports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["commit"].as_str().unwrap())
        .collect();
    assert_eq!(kept, commits.iter().rev().take(20).collect::<Vec<_>>());
    owner.retire(end()).unwrap();
}
