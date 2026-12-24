use super::{TempDir, compare, repo};
use std::{fs, path::Path, process::Command};

fn seeded(mode: &str) -> TempDir {
    let dir = repo();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"));
    let result = Command::new("python3")
        .arg("-I")
        .arg(source.join("tests/checks/fixture.py"))
        .arg(source.join("../../../test/contracts/store/schema.sql"))
        .arg(mode)
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    dir
}

#[test]
fn group_counts_exclude_setup_and_count_a_file_once() {
    let config = r#"{"checks":[{"name":"unit","runner":"vitest","tests":["unit/**"],"at":"edit"},
                 {"name":"nightly","runner":"vitest","tests":["unit/**"],"at":"manual"}],
                 "slow":{"include":["slow/**"]}}"#;
    let out = compare(&seeded("full"), Some(config), &[], 0);
    for result in ["1 pass, 1 fails, 1 not current", "3 not current", "2 fail"] {
        assert!(
            out.contains(&format!("Last result at revision 4: {result}\n")),
            "{out}"
        );
    }
    let one = compare(&seeded("one"), Some(config), &[], 0);
    assert!(!one.contains("\ntests\n"));
    assert!(one.contains("Last result at revision 4: 1 pass\n"));
}

#[test]
fn empty_unregistered_and_unreadable_do_not_invent_results() {
    for mode in ["absent", "old"] {
        let out = compare(&seeded(mode), None, &[], 0);
        assert!(!out.contains("Test files now"));
    }
    let empty = compare(&seeded("empty"), None, &[], 0);
    assert!(empty.contains("Test files now: 0") && !empty.contains("Last result"));
    let early = compare(&seeded("no-revision"), None, &[], 0);
    assert!(early.contains("Last result: 1 not current"));
}

/// 032-560: an edit's own tests can be stored ahead of the rest. The TypeScript
/// daemon has no such state, so nothing to compare with.
#[test]
fn a_revision_that_is_not_listed_completely_says_so() {
    let dir = seeded("part");
    let out = Command::new(env!("CARGO_BIN_EXE_squeal"))
        .arg("checks")
        .env("XDG_CONFIG_HOME", dir.path())
        .current_dir(dir.path())
        .output()
        .unwrap();
    let out = String::from_utf8(out.stdout).unwrap();
    let line = "Test files now: 1 (revision 4 is not completely listed yet)\n";
    assert!(out.contains(line), "{out}");
}

fn consent(dir: &TempDir, targets: &str) {
    let root = dir.path().canonicalize().unwrap();
    let xdg = root.join("xdg/squeal");
    fs::create_dir_all(&xdg).unwrap();
    let key = squeal_json::quote(root.to_str().unwrap());
    fs::write(
        xdg.join("containers.json"),
        format!(r#"{{"allow":{{{key}:{{"enabled":true,"targets":{targets}}}}}}}"#),
    )
    .unwrap();
}

const CONTAINERS: &str = r#"{
    "containers":{"backend":{"image":"org/backend"},"workers":{"image":"org/workers"}},
    "nodeTest":[{"name":"js","include":["*.js"],"container":"workers"}],
    "pytest":[{"name":"api","include":["test_*.py"],"container":"backend"}],
    "checks":[{"name":"unit","runner":"vitest","at":"edit"},
              {"name":"some","runner":"pytest","tests":["api/**"],"at":"pause"},
              {"name":"py","runner":"pytest","project":"api","at":"manual"}]
}"#;

#[test]
fn containers_without_a_store_need_consent_but_no_listing() {
    let dir = repo();
    let denied = compare(&dir, Some(CONTAINERS), &[], 0);
    assert!(denied.contains("--allow-container backend --allow-container workers"));
    consent(&dir, r#"["workers"]"#);
    let mixed = compare(&dir, Some(CONTAINERS), &[], 0);
    assert!(mixed.contains("workers allowed; Squeal never builds or pulls its image."));
    consent(&dir, r#""all""#);
    let allowed = compare(&dir, Some(CONTAINERS), &[], 0);
    assert!(allowed.contains("backend, workers allowed;") && !allowed.contains("not allowed"));
}

#[test]
fn partial_whole_and_default_owners_of_unlisted_projects() {
    let dir = seeded("one");
    consent(&dir, r#"["workers"]"#);
    let out = compare(&dir, Some(CONTAINERS), &[], 0);
    assert_eq!(
        out.matches("0 (excluding unlisted container projects: api)")
            .count(),
        2
    );
    assert!(
        out.contains("\ntests\n") && out.contains("0 (excluding unlisted container projects: js)")
    );
    let dir = seeded("listed");
    consent(&dir, r#""all""#);
    let out = compare(&dir, Some(CONTAINERS), &[], 0);
    assert!(!out.contains("unlisted container projects: api"));
    let all = r#"{"containers":{"backend":{"image":"org/backend"}},
        "pytest":[{"name":"api","include":["test_*.py"],"container":"backend"}]}"#;
    let out = compare(&dir, Some(all), &[], 0);
    assert!(out.contains("Test files now: 2\n") && !out.contains("excluding unlisted"));
}

#[test]
fn relative_home_without_xdg() {
    let dir = repo();
    let env = [("HOME", "relative"), ("XDG_CONFIG_HOME", "")];
    let out = super::compare_with(&dir, Some(CONTAINERS), &[], 0, &env);
    assert!(out.contains("not allowed in relative/.config/squeal/containers.json"));
}
