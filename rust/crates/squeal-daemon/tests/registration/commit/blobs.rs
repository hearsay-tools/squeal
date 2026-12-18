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
