//! 032-1227: `status --wait` in a worktree that has import lists of another one.
//! It answered with their results at once, and with the readers they name.
use super::*;
use squeal_json::{Value, parse};

fn json(r: &Two, args: &[&str]) -> (Option<i32>, Value, String) {
    let mut cmd = r.r.cmd(env!("CARGO_BIN_EXE_squeal"));
    let args = [&["status", "--json"], args].concat();
    let out = cmd.current_dir(&r.b).args(args).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let told = String::from_utf8_lossy(&out.stderr).into_owned();
    (out.status.code(), parse(&text).unwrap(), told)
}
fn started(slow: u32) -> Two {
    let two = Two::new(slow);
    let (code, text) = two.in_b(&["start"]);
    assert_eq!(code, Some(0), "{text}");
    two
}
/// The wait ends with the failure that only the list made here leads to.
#[track_caller]
fn fails(path: &str) {
    let two = started(2000);
    let (code, v, told) = json(&two, &["--wait", "60000", path]);
    let logs = two.logs();
    assert!(logs.contains("4 taken over from other worktrees"), "{logs}");
    assert_eq!(code, Some(1), "{told} {v:?} {logs}");
    assert_eq!(v["selection"]["result"], "fail", "{v:?}");
    assert!(v["selection"]["unreadImportLists"].is_null(), "{v:?}");
}

#[test]
#[ignore = "requires pnpm install"]
fn a_named_test_file_has_no_verdict_before_its_own_list_is_read() {
    fails("t0.test.mjs");
}
#[test]
#[ignore = "requires pnpm install"]
fn a_folder_has_no_verdict_before_the_lists_under_it_are_read() {
    fails(".");
}
/// The list that was taken over does not name the file.
#[test]
#[ignore = "requires pnpm install"]
fn a_source_file_selects_no_readers_before_all_lists_are_read() {
    fails("two.mjs");
}

#[test]
#[ignore = "requires pnpm install"]
fn a_wait_for_the_worktree_is_not_quiet_before_all_lists_are_read() {
    let two = started(2000);
    let (code, v, told) = json(&two, &["--wait", "60000"]);
    assert_eq!(code, Some(0), "{told}");
    assert_eq!(v["wait"]["outcome"], "news", "{told} {v:?}");
    assert_eq!(v["wait"]["transitions"], 1, "{told} {v:?}");
    assert!(told.contains("known failures 1"), "{told}");
}

/// At the deadline it says so, and that is no verdict.
#[test]
#[ignore = "requires pnpm install"]
fn a_wait_that_ends_before_says_which_lists_are_not_read_here() {
    let two = started(20_000);
    until(|| two.logs().contains("4 taken over from other worktrees"));
    let (code, v, told) = json(&two, &["--wait", "3000", "two.mjs"]);
    let s = &v["selection"];
    assert_eq!(code, Some(3), "{told} {v:?}");
    assert_eq!(s["reason"], "pending", "{told} {v:?}");
    assert_eq!(s["paths"][0]["kind"], "pending-discovery", "{v:?}");
    assert_eq!(s["unmatched"].as_array().map(Vec::len), Some(0), "{v:?}");
    assert!(s["unreadImportLists"].as_i64() > Some(0), "{v:?}");
    assert!(told.contains("came from another worktree"), "{told}");
    let (code, v, told) = json(&two, &["--wait", "2000", "t0.test.mjs"]);
    assert_eq!(code, Some(3), "{told} {v:?}");
    let file = &v["selection"]["testFiles"][0];
    assert_eq!(file["state"], "pending", "{v:?}");
    assert!(file["verdict"].is_null(), "{v:?}");
    let why = "1 with an import list from another worktree, not read here yet: t0.test.mjs";
    assert!(told.contains(why), "{told}");
    let (code, v, told) = json(&two, &["--wait", "2000"]);
    assert_eq!((code, &v["wait"]["outcome"]), (Some(0), &"timeout".into()));
    let more = told.contains("so more test files can be affected");
    assert!(more, "{told}");
    // Without a wait it tells what is stored, as before.
    let (code, v, told) = json(&two, &["t0.test.mjs"]);
    assert_eq!(code, Some(0), "{told} {v:?}");
}
