use super::*;
use squeal_daemon::{registration::Handle, writer};
use squeal_store::StoreKind;
use std::{
    os::unix::fs::PermissionsExt,
    time::{Duration, SystemTime},
};

fn assert_one_finding(repo: &Repo, owner: &Handle) {
    wait(|| latest(repo)["updated"] == Value::Bool(true));
    let report = latest(repo);
    assert_eq!(report["lint"]["findings"], 1, "{report:?}");
    assert_eq!(report["lint"]["notDetermined"], 0);
    assert_eq!(report["lint"]["running"], 0);
    assert!(report.get("waiting").is_none());
    owner.refresh(false, end()).unwrap();
    assert_eq!(latest(repo), report);
    let count: i64 = writer::snapshot(&repo.scratch, StoreKind::Lint, |tx| {
        tx.query_row(
            "SELECT count(*) FROM transitions t JOIN checks c ON t.check_id=c.id
                     WHERE path='case.js'",
            [],
            |r| r.get(0),
        )
    })
    .unwrap();
    assert_eq!(count, 1);
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn commit_during_first_listing_releases_only_the_proven_blob() {
    for edit in [false, true] {
        let repo = groups(true);
        let root = &repo.root;
        let config = root.join("squeal.config.json");
        let enabled = fs::read_to_string(&config).unwrap();
        fs::write(
            &config,
            enabled.replace("\"enabled\":true", "\"enabled\":false"),
        )
        .unwrap();
        git(root, &["commit", "-qam", "disabled"]);
        let pool = owners(&repo);
        let mut setup = settings(root);
        let home = root.parent().unwrap();
        setup.git = home.join("git");
        fs::write(&setup.git,r#"#!/bin/sh
if [ "$1" = ls-files ] && [ "$2" = --cached ] && [ "$3" = --others ] && [ "$4" = --exclude-standard ] && [ "$5" = -z ]; then
    : > ../listing
    n=0
    while [ ! -f ../resume ] && [ "$n" -lt 180 ]; do /bin/sleep .02; n=$((n+1)); done
fi
exec /usr/bin/git "$@"
"#).unwrap();
        fs::set_permissions(&setup.git, fs::Permissions::from_mode(0o700)).unwrap();
        let owner = pool.start(setup).unwrap();
        owner.refresh(false, end()).unwrap();
        let file = root.join("case.js");
        fs::write(&config, enabled).unwrap();
        fs::write(&file, "debugger;").unwrap();
        git(root, &["add", "."]);
        git(root, &["commit", "-qm", "enable and commit"]);
        owner.refresh(false, end()).unwrap();
        wait(|| home.join("listing").exists());
        let initial = latest(&repo);
        assert!(
            initial["waiting"]["lint"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|r| r["path"] == "case.js")),
            "{initial:?}"
        );
        if edit {
            fs::write(&file, "debugger; // unstaged").unwrap();
            owner.refresh(false, end()).unwrap();
        }
        fs::write(home.join("resume"), "").unwrap();
        if edit {
            wait(|| latest(&repo)["updated"] == Value::Bool(true));
            let report = latest(&repo);
            assert_eq!(report["lint"]["findings"], 0, "{report:?}");
            assert_eq!(report["lint"]["notDetermined"], 1, "{report:?}");
            assert_eq!(owner.last().unwrap().analysis[1].fail, 0);
        } else {
            assert_one_finding(&repo, &owner);
        }
        owner.retire(end()).unwrap();
    }
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn converted_and_literal_lint_releases_reject_unstaged_bytes() {
    for (bytes, edit) in [
        ("debugger;\r\n", false),
        ("debugger;\n", false),
        ("debugger;\r\n", true),
    ] {
        let repo = groups(true);
        let root = &repo.root;
        let pool = owners(&repo);
        let owner = pool.start(settings(root)).unwrap();
        owner.refresh(false, end()).unwrap();
        wait(|| owner.last().unwrap().analysis[1].revision == Some(0));
        fs::write(root.join(".gitattributes"), "*.js text eol=crlf\n").unwrap();
        let file = root.join("case.js");
        fs::write(&file, bytes).unwrap();
        git(root, &["add", "."]);
        if edit {
            fs::write(&file, "debugger; // unstaged\r\n").unwrap();
        }
        fs::File::open(&file)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(10))
            .unwrap();
        git(root, &["commit", "-qm", "change"]);
        owner.refresh(false, end()).unwrap();
        if edit {
            let report = latest(&repo);
            assert!(
                !report["waiting"]["lint"]
                    .as_array()
                    .is_some_and(|rows| rows.iter().any(|r| r["path"] == "case.js"))
            );
            wait(|| {
                owner.last().unwrap().analysis[1]
                    .revision
                    .is_some_and(|r| r > 0)
            });
            assert_eq!(owner.last().unwrap().analysis[1].fail, 0);
        } else {
            assert_one_finding(&repo, &owner);
        }
        owner.retire(end()).unwrap();
    }
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn disabled_and_unavailable_lint_do_not_leave_waiters() {
    for enabled in [false, true] {
        let repo = groups(enabled);
        let root = &repo.root;
        if enabled {
            fs::remove_file(root.join("node_modules/oxlint")).unwrap();
        }
        let pool = owners(&repo);
        let owner = pool.start(settings(root)).unwrap();
        owner.refresh(false, end()).unwrap();
        wait(|| owner.last().unwrap().analysis[1].problem == enabled);
        fs::write(root.join("case.js"), "debugger;").unwrap();
        git(root, &["add", "."]);
        git(root, &["commit", "-qm", "not available"]);
        owner.refresh(false, end()).unwrap();
        wait(|| latest(&repo).get("waiting").is_none());
        let report = latest(&repo);
        if enabled {
            assert!(
                report["lint"]["notRun"]
                    .as_str()
                    .is_some_and(|s| s.starts_with("off:")),
                "{report:?}"
            );
        } else {
            assert!(report.get("lint").is_none());
        }
        owner.retire(end()).unwrap();
    }
}
