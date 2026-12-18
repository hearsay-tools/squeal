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
}

fn lint_meta(repo: &Repo, name: &str) -> Value {
    writer::snapshot(&repo.scratch, StoreKind::Lint, |tx| {
        tx.query_row(
            "SELECT value FROM meta WHERE key LIKE ?",
            [format!("lint-{name}:%:oxlint")],
            |r| r.get::<_, String>(0),
        )
        .optional()
    })
    .unwrap()
    .map_or(Value::Null, |v| {
        squeal_json::parse(&v).unwrap_or(Value::from(v))
    })
}

fn assert_released(repo: &Repo, path: &str, blob: &Value) {
    let (state, transitions): (String, i64) =
        writer::snapshot(&repo.scratch, StoreKind::Lint, |tx| {
            tx.query_row(
                "SELECT s.outcome, (SELECT count(*) FROM transitions t WHERE t.check_id=c.id)
             FROM states s JOIN checks c ON s.check_id=c.id WHERE c.path=?",
                [path],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
        })
        .unwrap();
    assert_eq!((state.as_str(), transitions), ("fail", 1), "{path}");
    assert!(blob.as_str().is_some());
    assert_eq!(&lint_meta(repo, "release")[path], blob);
    assert_eq!(&lint_meta(repo, "committed")[path][0], blob);
}

enum Listing {
    Single,
    Edit,
    Empty,
    Other,
    Partial,
    Recovered,
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn commit_during_first_listing_releases_only_the_proven_blob() {
    gated_listing(Listing::Single);
    gated_listing(Listing::Edit);
    gated_listing(Listing::Partial);
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn first_listing_survives_an_empty_commit() {
    gated_listing(Listing::Empty);
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn first_listing_merges_a_disjoint_commit() {
    gated_listing(Listing::Other);
}

#[test]
#[ignore = "requires paired Node executables and pnpm install"]
fn first_listing_rechecks_a_previously_unavailable_provider() {
    gated_listing(Listing::Recovered);
}

fn gated_listing(scenario: Listing) {
    let repo = groups(true);
    let root = &repo.root;
    let config = root.join("squeal.config.json");
    let enabled = fs::read_to_string(&config).unwrap();
    let disable = || {
        fs::write(
            &config,
            enabled.replace("\"enabled\":true", "\"enabled\":false"),
        )
        .unwrap();
        git(root, &["commit", "-qam", "disabled"]);
    };
    let oxlint = root.join("node_modules/oxlint");
    let home = root.parent().unwrap();
    if matches!(scenario, Listing::Recovered) {
        fs::rename(&oxlint, home.join("oxlint")).unwrap();
    } else {
        disable();
    }
    let pool = owners(&repo);
    let mut setup = settings(root);
    setup.git = home.join("git");
    fs::write(&setup.git,r#"#!/bin/sh
if [ "$1" = ls-files ] && [ "$2" = --cached ] && [ "$3" = --others ] && [ "$4" = --exclude-standard ] && [ "$5" = -z ] && [ -f ../armed ]; then
    : > ../listing
    n=0
    while [ ! -f ../resume ] && [ "$n" -lt 500 ]; do /bin/sleep .02; n=$((n+1)); done
fi
exec /usr/bin/git "$@"
"#).unwrap();
    fs::set_permissions(&setup.git, fs::Permissions::from_mode(0o700)).unwrap();
    let owner = pool.start(setup).unwrap();
    owner.refresh(false, end()).unwrap();
    if matches!(scenario, Listing::Recovered) {
        wait(|| owner.last().unwrap().analysis[1].problem);
        assert!(
            lint_meta(&repo, "off")
                .as_str()
                .unwrap()
                .contains("no oxlint installed")
        );
        disable();
        owner.refresh(false, end()).unwrap();
        wait(|| {
            let p = owner.last().unwrap().analysis[1];
            p.revision == Some(1) && !p.pending && !p.problem
        });
        fs::rename(home.join("oxlint"), oxlint).unwrap();
    }
    fs::write(home.join("armed"), "").unwrap();
    let file = root.join("case.js");
    fs::write(&config, enabled).unwrap();
    fs::write(&file, "debugger;").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "enable and commit"]);
    owner.refresh(false, end()).unwrap();
    wait(|| home.join("listing").exists());
    let initial = latest(&repo);
    if matches!(scenario, Listing::Recovered) {
        assert_eq!(
            initial["lint"]["notRun"], "the lint pass has not listed the changed files yet",
            "{initial:?}"
        );
    }
    let blob = &initial["waiting"]["lint"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["path"] == "case.js")
        .unwrap()["blob"];
    assert_eq!(*blob, "9f5fb105ad0c20b0da939d34cc529c8baf241b0c");
    if matches!(scenario, Listing::Edit) {
        fs::write(&file, "debugger; // unstaged").unwrap();
        owner.refresh(false, end()).unwrap();
    }
    let second = matches!(scenario, Listing::Empty | Listing::Other | Listing::Partial);
    if second {
        if matches!(scenario, Listing::Partial) {
            // A's raw bytes are still on disk, but no longer committed in B.
            fs::write(&file, "debugger; // staged").unwrap();
            git(root, &["add", "case.js"]);
            fs::write(&file, "debugger;").unwrap();
        } else if matches!(scenario, Listing::Other) {
            fs::write(root.join("other.js"), "debugger;").unwrap();
            git(root, &["add", "."]);
        }
        git(root, &["commit", "--allow-empty", "-qm", "second"]);
        owner.refresh(false, end()).unwrap();
        let saved = published(&repo);
        assert_order(&saved, &initial);
        if matches!(scenario, Listing::Other) {
            assert_eq!(
                saved["reports"][0]["waiting"]["lint"][0]["path"],
                "other.js"
            );
        }
    }
    let revision = latest(&repo)["revision"].as_i64();
    fs::write(home.join("resume"), "").unwrap();
    if matches!(scenario, Listing::Edit) {
        wait(|| latest(&repo)["updated"] == Value::Bool(true));
        let report = latest(&repo);
        assert_eq!(report["lint"]["findings"], 0, "{report:?}");
        assert_eq!(report["lint"]["notDetermined"], 1, "{report:?}");
        assert_unreleased(&repo, &owner);
    } else {
        wait(|| {
            let p = owner.last().unwrap().analysis[1];
            p.revision == revision && p.wake_at.is_none()
        });
        assert!(!owner.last().unwrap().analysis[1].problem);
        assert_eq!(lint_meta(&repo, "cursor")["revision"].as_i64(), revision);
        assert!(lint_meta(&repo, "off").is_null());
        if matches!(scenario, Listing::Partial) {
            assert_unreleased(&repo, &owner);
        } else {
            if matches!(scenario, Listing::Other) {
                assert_released(&repo, "other.js", blob);
            }
            assert_released(&repo, "case.js", blob);
            if !matches!(scenario, Listing::Empty) {
                assert_one_finding(&repo, &owner);
            }
        }
        if second {
            owner.refresh(false, end()).unwrap();
            assert_order(&published(&repo), &initial);
        }
    }
    owner.retire(end()).unwrap();
}

fn assert_unreleased(repo: &Repo, owner: &Handle) {
    assert_eq!(owner.last().unwrap().analysis[1].fail, 0);
    assert!(lint_meta(repo, "release")["case.js"].is_null());
    assert!(lint_meta(repo, "committed")["case.js"].is_null());
}

fn assert_order(saved: &Value, initial: &Value) {
    let rows = saved["reports"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["commit"], saved["seen"]);
    assert_eq!(rows[0]["from"], initial["commit"]);
    assert_eq!(rows[1]["commit"], initial["commit"]);
    assert!(rows[1].get("waiting").is_none());
    assert!(rows[1].get("updated").is_none());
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
            assert_released(&repo, "case.js", &lint_meta(&repo, "release")["case.js"]);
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
            assert_unreleased(&repo, &owner);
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
