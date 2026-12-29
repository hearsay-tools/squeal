//! 019 D6: waiting is not permission to run a check before its moment.
use super::{Repo, queue::hook};
use std::{fs, os::unix::fs::PermissionsExt};

fn fixture(config: &str) -> Repo {
    start(Repo::new(), config)
}

fn start(r: Repo, config: &str) -> Repo {
    fs::write(r.root.join("squeal.config.json"), config).unwrap();
    r.run(&["start"], 0);
    r.status(&["--wait=10000", "x.test.mjs"], 0);
    hook(&r, "a", "session-start", "SessionStart");
    hook(&r, "a", "user-prompt-submit", "UserPromptSubmit");
    fs::write(r.root.join("left.test.mjs"), "import {writeFileSync} from 'node:fs'; writeFileSync(new URL('../ran', import.meta.url), 'ran');\n").unwrap();
    r
}

#[test]
fn a_manual_group_is_left_out_of_a_mixed_verdict_but_can_be_run() {
    let r = fixture(
        r#"{"coverage":{"enabled":false},"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"checks":[{"name":"suite","runner":"nodeTest","at":"manual","tests":["left.test.mjs"]}]}"#,
    );
    let v = r.status(&["--wait=10000", "x.test.mjs", "left.test.mjs"], 0);
    let wait = &v["wait"];
    assert!(!r.home.join("ran").exists(), "{wait}");
    assert_eq!(wait["verdict"]["testFiles"], 1);
    assert_eq!(wait["leftForPause"][0]["path"], "left.test.mjs");
    assert_eq!(wait["testFiles"][1]["state"], "pending");
    assert_eq!(wait["testFiles"][1]["command"], "squeal run suite");
    let text = r.run(&["status", "--wait=5000", "left.test.mjs"], 3);
    assert!(
        text.contains("run suite left.test.mjs --wait 60000"),
        "{text}"
    );
    let focused = r.status(&["--wait=5000", "--check", "one", "left.test.mjs"], 3);
    assert_eq!(focused["wait"]["reason"], "paused", "{focused}");
    assert!(!r.home.join("ran").exists());
    fs::write(r.root.join("x.test.mjs"), "throw Error('failed')\n").unwrap();
    let failed = r.status(&["--wait=10000", "."], 1);
    assert_eq!(failed["wait"]["verdict"]["testFiles"], 1);
    assert_eq!(failed["wait"]["leftForPause"][0]["path"], "left.test.mjs");
    assert!(!r.home.join("ran").exists());
    r.run(&["run", "suite", "left.test.mjs", "--wait=10000"], 0);
    assert!(r.home.join("ran").exists());
    assert_eq!(
        r.status(&["--wait=5000", "left.test.mjs"], 0)["wait"]["result"],
        "pass"
    );
}

#[test]
fn no_named_wait_opens_a_moment_during_a_turn() {
    for moment in ["pause", "commit", "stop", "idle"] {
        let config = if moment == "idle" {
            r#"{"coverage":{"enabled":false},"nodeTest":[{"name":"app","include":["x.test.mjs"]},{"name":"later","include":["left.test.mjs"],"slow":true}],"slow":{"trigger":"idle"}}"#.to_owned()
        } else {
            r#"{"coverage":{"enabled":false},"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"checks":[{"name":"suite","runner":"nodeTest","at":"MOMENT","tests":["left.test.mjs"]}]}"#.replace("MOMENT", moment)
        };
        let r = fixture(&config);
        let v = r.status(&["--wait=5000", "left.test.mjs"], 3);
        let wait = &v["wait"];
        assert_eq!(wait["outcome"], "slow", "{moment} {wait}");
        assert_eq!(wait["reason"], "paused");
        assert_eq!(wait["leftForPause"][0]["path"], "left.test.mjs");
        assert_eq!(wait["verdict"]["testFiles"], 0);
        let cmd = if moment == "idle" {
            "squeal run --slow"
        } else {
            "squeal run suite"
        };
        assert_eq!(wait["testFiles"][0]["command"], cmd, "{moment} {wait}");
        assert!(!r.home.join("ran").exists(), "{moment} {wait}");
    }
}

#[test]
fn a_manual_file_with_no_run_yet_is_not_a_retry_candidate() {
    let r = Repo::new();
    fs::write(r.root.join("squeal.config.json"), r#"{"coverage":{"enabled":false},"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"checks":[{"name":"suite","runner":"nodeTest","at":"manual"}]}"#).unwrap();
    r.run(&["start"], 0);
    let v = r.status(&["--wait=10000", "x.test.mjs"], 3);
    let wait = &v["wait"];
    assert!(wait["asked"].is_null(), "{wait}");
    assert_eq!(wait["outcome"], "slow");
    assert_eq!(wait["leftForPause"][0]["path"], "x.test.mjs");
    assert_eq!(wait["testFiles"][0]["state"], "pending");
}

fn due(moment: &str) -> Repo {
    due_in(Repo::new(), moment)
}

fn due_in(r: Repo, moment: &str) -> Repo {
    let config = r#"{"coverage":{"enabled":false},"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"checks":[{"name":"suite","runner":"nodeTest","at":"MOMENT","tests":["left.test.mjs"]}]}"#.replace("MOMENT", moment);
    let r = start(r, &config);
    let closed = r.status(&["--wait=5000", "left.test.mjs"], 3);
    assert_eq!(closed["wait"]["reason"], "paused", "{closed}");
    assert!(!r.home.join("ran").exists());
    r
}

fn current(r: &Repo, mixed: bool) {
    let mut args = vec!["--wait=10000", "left.test.mjs"];
    if mixed {
        args.push("x.test.mjs");
    }
    let v = r.status(&args, 0);
    let wait = &v["wait"];
    assert_eq!(
        wait["verdict"]["testFiles"],
        if mixed { 2 } else { 1 },
        "{wait}"
    );
    assert_eq!(wait["leftForPause"], squeal_json::array![], "{wait}");
    assert!(wait["asked"].is_null(), "{wait}");
    assert!(r.home.join("ran").exists());
}

fn git(r: &Repo, args: &[&str]) -> String {
    let out = r
        .cmd("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.org"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn commit(r: &Repo, amend: bool) {
    git(r, &["add", "."]);
    git(
        r,
        if amend {
            &["commit", "--amend", "-qm", "amended"]
        } else {
            &["commit", "-qm", "new"]
        },
    );
}

#[test]
fn a_named_wait_includes_work_owed_to_the_commit_just_made() {
    for mixed in [false, true] {
        let r = due("commit");
        commit(&r, false);
        current(&r, mixed);
    }
}

#[test]
fn a_mixed_wait_includes_work_owed_to_the_amendment_just_made() {
    let r = due("commit");
    commit(&r, true);
    current(&r, true);
}

#[test]
fn a_wait_just_after_the_turn_ends_includes_due_pause_work() {
    for mixed in [false, true] {
        let r = due("pause");
        hook(&r, "a", "stop", "Stop");
        current(&r, mixed);
    }
}

// Both a failed comparison and one that finds no work close this HEAD.
// A queued file alone does not distinguish either case from a comparison
// still in flight. Check that the wait saw the decision before it returned.
fn left_after_comparison(r: &Repo, failed: bool) {
    let v = r.status(&["--wait=10000", "left.test.mjs"], 3);
    let wait = &v["wait"];
    assert_eq!(wait["reason"], "paused", "{wait}");
    assert_eq!(wait["outcome"], "slow", "{wait}");
    assert_eq!(wait["leftForPause"][0]["path"], "left.test.mjs");
    assert!(!r.home.join("ran").exists());
    let db = rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite")).unwrap();
    let value: String = db
        .query_row(
            "SELECT value FROM meta WHERE key LIKE 'commit-reports:%'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let report = squeal_json::parse(&value).unwrap();
    assert_eq!(
        report["seen"],
        git(r, &["rev-parse", "HEAD"]).as_str(),
        "{report}"
    );
    assert_eq!(
        report["reports"][0]["failed"].as_str().is_some(),
        failed,
        "{report}"
    );
}

#[test]
fn a_commit_that_does_not_select_the_file_releases_the_wait() {
    let r = due("commit");
    git(&r, &["commit", "--allow-empty", "-qm", "unrelated"]);
    left_after_comparison(&r, false);
}

#[test]
fn a_failed_commit_reader_releases_the_wait_without_a_run() {
    let r = Repo::new();
    let shim = r.home.join("bin/git");
    fs::create_dir_all(shim.parent().unwrap()).unwrap();
    fs::write(
        &shim,
        r#"#!/bin/sh
case " $* " in *" ls-tree "*) exit 1 ;; esac
exec /usr/bin/git "$@"
"#,
    )
    .unwrap();
    fs::set_permissions(shim, fs::Permissions::from_mode(0o755)).unwrap();
    let r = due_in(r, "commit");
    commit(&r, false);
    left_after_comparison(&r, true);
}

#[test]
fn a_closed_page_before_the_refresh_head_cannot_settle_a_wait_at_the_same_revision() {
    use super::relay::Relay;
    use std::sync::{Arc, Mutex};
    let r = due("commit");
    let pages = Arc::new(Mutex::new(Vec::new()));
    let logged = pages.clone();
    let relay = Relay::telling(
        &r,
        |_| false,
        move |cut| {
            if cut.get("withdrawals").is_some() {
                let mut seen = logged.lock().unwrap();
                seen.push(cut.clone());
                if seen.len() == 2 {
                    *cut = seen[0].clone();
                }
            }
        },
    );
    let wait = || {
        let out = r
            .cmd(env!("CARGO_BIN_EXE_squeal"))
            .env("XDG_RUNTIME_DIR", relay.runtime())
            .args(["status", "--wait=10000", "left.test.mjs"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(3), "{out:?}");
    };
    wait();
    // Retain just the first page even if the first wait needed several looks.
    pages.lock().unwrap().truncate(1);
    git(&r, &["commit", "--allow-empty", "-qm", "unrelated"]);
    wait();
    relay.drain();
    let pages = pages.lock().unwrap();
    let at = |i: usize| &pages[i];
    assert_eq!(
        at(0).get("observation").unwrap()["revision"],
        at(1).get("observation").unwrap()["revision"]
    );
    assert_ne!(at(0).get("withdrawals"), at(1).get("withdrawals"));
    assert!(pages.len() >= 3, "accepted a page for the previous HEAD");
}
