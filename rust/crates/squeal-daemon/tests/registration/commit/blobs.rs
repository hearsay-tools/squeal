use super::*;

#[test]
#[ignore = "requires paired Node executables"]
fn git_conversion_and_unanswered_are_distinct_from_unstaged() {
    use std::{
        os::unix::fs::PermissionsExt,
        time::{Duration, SystemTime},
    };
    let repo = Repo::live(journal::PASS, false);
    let root = &repo.root;
    let shim = root.parent().unwrap().join("git-convert");
    fs::write(&shim,"#!/bin/sh\nif [ \"$1\" = hash-object ] && [ -f ../silent ]; then exit 42; fi\nexec /usr/bin/git \"$@\"\n").unwrap();
    fs::set_permissions(&shim, fs::Permissions::from_mode(0o700)).unwrap();
    let mut setup = settings(root);
    setup.git = shim;
    let pool = owners(&repo);
    let owner = pool.start(setup).unwrap();
    owner.refresh(false, end()).unwrap();
    fs::write(root.join(".gitattributes"), "*.mjs text eol=crlf\n").unwrap();
    let path = root.join("x.test.mjs");
    fs::write(&path, format!("{}\r\n// converted\r\n", journal::PASS)).unwrap();
    fs::File::open(path)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(10))
        .unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "converted"]);
    owner.refresh(false, end()).unwrap();
    assert_eq!(latest(&repo)["tests"]["notDetermined"], 0);
    fs::write(root.parent().unwrap().join("silent"), "").unwrap();
    git(root, &["commit", "--allow-empty", "-qm", "unanswered"]);
    owner.refresh(false, end()).unwrap();
    let report = latest(&repo);
    assert_eq!(report["tests"]["unanswered"], 1, "{report:?}");
    assert_eq!(
        report["tests"]["notDeterminedFiles"][0]["unanswered"][0],
        "x.test.mjs"
    );
    owner.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn changed_installed_patch_is_an_environment_difference() {
    let repo = groups(false);
    let root = &repo.root;
    fs::write(root.join("bun.lock"), "lock").unwrap();
    fs::create_dir(root.join("patches")).unwrap();
    let patch = root.join("patches/pkg.patch");
    fs::write(&patch, "before").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    let pool = owners(&repo);
    let owner = pool.start(settings(root)).unwrap();
    owner.refresh(false, end()).unwrap();
    fs::write(patch, "after").unwrap();
    git(root, &["commit", "--allow-empty", "-qm", "not the patch"]);
    owner.refresh(false, end()).unwrap();
    let report = latest(&repo);
    assert_eq!(
        report["tests"]["notDeterminedFiles"][0]["through"][0], "patches/pkg.patch",
        "{report:?}"
    );
    owner.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn deleted_lock_cannot_borrow_a_disk_failure_even_with_fallback() {
    for fallback in [false, true] {
        let repo = groups(false);
        let root = &repo.root;
        fs::write(root.join("bun.lock"), "lock").unwrap();
        if fallback {
            fs::write(root.join("bun.lockb"), "fallback").unwrap();
        }
        git(root, &["add", "."]);
        git(root, &["commit", "-qm", "base"]);
        let pool = owners(&repo);
        let owner = pool.start(settings(root)).unwrap();
        owner.refresh(false, end()).unwrap();
        fs::remove_file(root.join("bun.lock")).unwrap();
        fs::write(
            root.join("x.test.mjs"),
            r#"import fs from 'node:fs'; import test from 'node:test';
            test('works',()=>fs.readFileSync(new URL('./bun.lock',import.meta.url)));"#,
        )
        .unwrap();
        git(root, &["add", "x.test.mjs"]);
        git(root, &["commit", "-qm", "test only"]);
        owner.refresh(false, end()).unwrap();
        let report = latest(&repo);
        let tests = &report["tests"];
        assert_eq!(tests["notDetermined"], 1, "{report:?}");
        assert_eq!(
            tests["notDeterminedFiles"][0]["through"],
            Value::from(vec!["bun.lock"])
        );
        assert_eq!(tests["running"], 0);
        assert_eq!(tests["failures"], 0);
        assert!(report.get("waiting").is_none());
        // Force a real failure at the working-tree key. A second report
        // must not attribute that known failure to the clean commit.
        owner
            .request(
                vec![squeal_store::repos::TestFileRef::new("app", "x.test.mjs")],
                10000,
                end(),
            )
            .unwrap();
        wait(|| owner.status(true, end()).unwrap().detail.unwrap().files[0].current);
        git(root, &["commit", "--allow-empty", "-qm", "again"]);
        owner.refresh(false, end()).unwrap();
        let next = latest(&repo);
        assert_eq!(next["tests"]["failures"], 0, "{next:?}");
        assert_eq!(next["tests"]["notDetermined"], 1);
        owner.retire(end()).unwrap();
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn only_the_effective_lock_triggers_commit_work() {
    let repo = groups(false);
    let root = &repo.root;
    for path in ["bun.lock", "bun.lockb"] {
        fs::write(root.join(path), path).unwrap();
    }
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "base"]);
    let (pool, capacity) = single_slot(&repo);
    let _lease = capacity.try_backlog(0).unwrap();
    let owner = pool.start(settings(root)).unwrap();
    owner.refresh(false, end()).unwrap();
    fs::write(root.join("bun.lockb"), "unused").unwrap();
    git(root, &["add", "."]);
    fs::write(root.join("bun.lockb"), "still unused").unwrap();
    git(root, &["commit", "-qm", "unused"]);
    owner.refresh(false, end()).unwrap();
    let report = latest(&repo);
    assert_eq!(report["tests"]["running"], 0);
    assert_eq!(report["tests"]["notDetermined"], 0);
    git(root, &["checkout", "--", "bun.lockb"]);
    git(root, &["rm", "-q", "bun.lock"]);
    git(root, &["commit", "-qm", "effective deletion"]);
    owner.refresh(false, end()).unwrap();
    let next = latest(&repo);
    assert_eq!(next["tests"]["running"], 1, "{next:?}");
    owner.retire(end()).unwrap();
}
