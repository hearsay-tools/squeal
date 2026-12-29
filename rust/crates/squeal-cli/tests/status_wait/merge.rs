//! The index, not conflict markers or MERGE_HEAD, owns the hold (032-1138).
use super::{Repo, queue::hook};
use squeal_json::Value;
use std::{
    fs,
    time::{Duration, Instant},
};

fn git(r: &Repo, args: &[&str], code: i32) {
    let out = r
        .cmd("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.org"])
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(code), "{args:?} {out:?}");
}

fn diverged() -> Repo {
    let r = Repo::new();
    git(&r, &["branch", "-M", "ours"], 0);
    git(&r, &["checkout", "-qb", "side"], 0);
    for branch in ["side", "ours"] {
        git(&r, &["checkout", "-q", branch], 0);
        fs::write(
            r.root.join("x.test.mjs"),
            format!("import test from 'node:test'; test('{branch}',()=>{{}});\n"),
        )
        .unwrap();
        fs::write(r.root.join("a"), branch).unwrap();
        git(&r, &["add", "x.test.mjs", "a"], 0);
        git(&r, &["commit", "-qm", branch], 0);
    }
    r
}

fn hold(r: &Repo, count: i64) -> Value {
    let end = Instant::now() + Duration::from_secs(8);
    loop {
        let v = r.status(&[], 0);
        let h = &v["holds"][0];
        if count == 0 && v["holds"].is_null()
            || h["cause"] == "merge" && h["pathCount"].as_i64() == Some(count)
        {
            return h.clone();
        }
        assert!(Instant::now() < end, "{v}");
        std::thread::sleep(Duration::from_millis(80));
    }
}

#[test]
fn one_hold_through_partial_resolution_then_add_alone_wakes_validation() {
    let r = diverged();
    r.run(&["start"], 0);
    let base = r.status(&["--wait=10000", "x.test.mjs"], 0);
    hook(&r, "a", "session-start", "SessionStart");
    let next = || hook(&r, "a", "post-tool-batch", "PostToolUse");
    next();
    git(&r, &["merge", "side"], 1);
    let first = hold(&r, 2);
    assert_eq!(first["paths"][0], "a");
    assert_eq!(first["paths"][1], "x.test.mjs");
    assert_eq!(first["revision"], base["revision"]);
    let told = next();
    assert!(
        told.contains("validation on hold at revision") && !told.contains("FAIL"),
        "{told}"
    );
    assert_eq!(next(), "");
    git(&r, &["add", "a"], 0);
    let remaining = hold(&r, 1);
    assert_eq!(remaining["since"], first["since"]);
    assert_eq!(remaining["revision"], first["revision"]);
    assert_eq!(remaining["paths"][0], "x.test.mjs");
    let text = r.run(&["status", "--wait=3000"], 3);
    assert!(
        text.lines()
            .nth(1)
            .unwrap()
            .starts_with("On hold: unresolved merge since "),
        "{text}"
    );
    assert!(
        text.lines().last().unwrap().starts_with(
            "On hold: unresolved merge, git lists 1 unmerged path (x.test.mjs); no verdict"
        ),
        "{text}"
    );
    let named = r.status(&["--wait=3000", "x.test.mjs"], 3);
    assert_eq!(named["wait"]["outcome"], "on-hold");
    assert_eq!(named["selection"]["reason"], "on-hold");
    assert_eq!(named["selection"]["result"], "none");
    assert_eq!(named["selection"]["testFiles"][0]["state"], "pending");
    assert!(named["selection"]["testFiles"][0]["verdict"].is_null());
    assert_eq!(
        named["selection"]["testFiles"][0]["reason"],
        "queued, on hold for the unresolved merge (git lists x.test.mjs unmerged)"
    );
    let named_text = r.run(&["status", "--wait=3000", "x.test.mjs"], 3);
    assert!(
        named_text
            .contains("queued, on hold for the unresolved merge (git lists x.test.mjs unmerged)"),
        "{named_text}"
    );
    git(&r, &["checkout", "--theirs", "x.test.mjs"], 0);
    assert_eq!(r.status(&["--wait=3000"], 3)["wait"]["outcome"], "on-hold");
    git(&r, &["add", "x.test.mjs"], 0);
    let resolved = r.status(&["--wait=10000", "x.test.mjs"], 0);
    assert!(resolved["holds"].is_null());
    let again = next();
    assert!(
        again.contains("validating again at revision") && !again.contains("FAIL"),
        "{again}"
    );
    assert_eq!(next(), "");
    git(&r, &["commit", "-qm", "resolved"], 0);
    assert!(r.status(&["--wait=10000"], 0)["holds"].is_null());
}

#[test]
fn conflict_at_start_and_no_stale_hold_when_resolved_offline() {
    let r = diverged();
    git(&r, &["cherry-pick", "side"], 1);
    let mut child = r.start();
    hold(&r, 2);
    child.kill().unwrap();
    child.wait().unwrap();
    let mut child = r.start();
    hold(&r, 2);
    git(&r, &["cherry-pick", "--abort"], 0);
    hold(&r, 0);
    git(&r, &["rebase", "side"], 1);
    hold(&r, 2);
    child.kill().unwrap();
    child.wait().unwrap();
    git(&r, &["rebase", "--abort"], 0);
    r.run(&["start"], 0);
    let pass = r.status(&["--wait=10000", "x.test.mjs"], 0);
    assert!(pass["holds"].is_null());
    git(&r, &["merge", "side"], 1);
    hold(&r, 2);
    git(&r, &["merge", "--abort"], 0);
    hold(&r, 0);
}
