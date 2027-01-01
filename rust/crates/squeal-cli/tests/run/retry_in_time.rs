//! 032-1046: `squeal retry` while the file runs. That run began before the
//! user asked, so it says nothing of what was repaired since, and the retry
//! gets a run of its own. Mostly it is the second look at a new failure, which
//! Squeal makes by itself (032-904).
use super::{
    CONFIG, Repo, Value,
    repairs::{gate, until},
};
use std::{fs, process::Stdio};

const X: &str = "x.test.mjs";

/// Marks each of its runs with one byte beside the repository, fails in the
/// first `red` of them, and stays in run `n` while `hold<n>` exists.
fn repo(red: usize) -> Repo {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    let text = "import test from 'node:test';
import {appendFileSync,existsSync,readFileSync} from 'node:fs';
appendFileSync('../runs','x');
const n=readFileSync('../runs','utf8').length;
test('works',async()=>{
 while(existsSync('../hold'+n))await new Promise(r=>setTimeout(r,10));
 if(n<=RED)throw Error('red');
});";
    r.put(X, &text.replace("RED", &red.to_string()));
    r
}
fn hold(r: &Repo, n: usize) {
    r.put(&format!("../hold{n}"), "");
}
fn release(r: &Repo, n: usize) {
    fs::remove_file(r.root.join(format!("../hold{n}"))).unwrap();
}
/// How often the file itself began.
fn began(r: &Repo) -> usize {
    fs::read(r.root.join("../runs")).map_or(0, |b| b.len())
}
/// The first run has failed, and the second look at it is open.
fn looking(red: usize) -> Repo {
    let r = repo(red);
    hold(&r, 2);
    r.cli(&["run", "tests", "--wait", "30000"], 1);
    until(|| began(&r) == 2);
    r
}
fn retry(r: &Repo, session: &str) {
    let mut cmd = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    cmd.env("CLAUDE_CODE_SESSION_ID", session)
        .args(["retry", X, "--reason", "environment"]);
    let out = cmd.output().unwrap();
    assert!(out.status.success(), "{out:?}");
}
fn rows(r: &Repo) -> Vec<Value> {
    let sql = "SELECT value FROM meta WHERE key='retries'";
    let raw: String = r.db().query_row(sql, [], |row| row.get(0)).unwrap();
    squeal_json::parse(&raw)
        .unwrap()
        .as_array()
        .unwrap()
        .to_vec()
}
/// The daemon has read the retry number `n`, and had the time to ask for a run.
fn read(r: &Repo, n: usize) {
    until(|| !rows(r)[n]["claim"].is_null());
    std::thread::sleep(std::time::Duration::from_millis(500));
}
/// How the retry number `n` ended, and the run that it names.
fn end(r: &Repo, n: usize) -> (String, String) {
    until(|| !rows(r)[n]["end"].is_null());
    let end = rows(r)[n]["end"].clone();
    let text = |name: &str| end[name].as_str().unwrap_or_default().to_owned();
    (text("outcome"), text("runId"))
}
/// Nothing runs any more, and the file ran `n` times.
fn rests(r: &Repo, n: usize) {
    r.cli(&["status", "--wait", "20000", X], 0);
    std::thread::sleep(std::time::Duration::from_millis(1_000));
    assert_eq!(began(r), n);
}

#[test]
fn a_retry_during_the_second_look_gets_a_run_of_its_own() {
    let r = looking(2);
    retry(&r, "one");
    read(&r, 0);
    assert_eq!(began(&r), 2);
    release(&r, 2);
    assert_eq!(end(&r, 0).0, "passed");
    rests(&r, 3);
}

#[test]
fn two_sessions_that_ask_during_the_second_look_share_one_run() {
    // Also once the daemon has asked for the run of the first one, which waits.
    for queued in [false, true] {
        let r = looking(2);
        retry(&r, "one");
        if queued {
            read(&r, 0);
            std::thread::sleep(std::time::Duration::from_millis(2_500));
        }
        retry(&r, "two");
        read(&r, 1);
        release(&r, 2);
        let first = end(&r, 0);
        assert_eq!((&*first.0, &first), ("passed", &end(&r, 1)), "{queued}");
        rests(&r, 3);
    }
}

/// The second session repaired something while the first one's retry ran.
#[test]
fn a_session_that_asks_during_the_retry_of_another_gets_a_run_of_its_own() {
    let r = looking(3);
    hold(&r, 3);
    retry(&r, "one");
    read(&r, 0);
    release(&r, 2);
    until(|| began(&r) == 3);
    retry(&r, "two");
    // Longer than the daemon takes to read the retries again.
    std::thread::sleep(std::time::Duration::from_millis(2_500));
    release(&r, 3);
    let (first, second) = (end(&r, 0), end(&r, 1));
    assert_eq!((&*first.0, &*second.0), ("failed", "passed"));
    assert_ne!(first.1, second.1);
    rests(&r, 4);
}

/// Somebody forced this run, before the retry was asked.
#[test]
fn a_retry_during_a_forced_run_gets_a_run_of_its_own() {
    let r = repo(3);
    r.cli(&["run", "tests", "--wait", "30000"], 1);
    until(|| r.db().query_row(ENDED, [], |row| row.get(0)) == Ok(2));
    hold(&r, 3);
    let mut cmd = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    cmd.args(["run", "--all", "--force", "--wait", "30000"]);
    let forced = cmd.stdout(Stdio::piped()).spawn().unwrap();
    until(|| began(&r) == 3);
    retry(&r, "one");
    read(&r, 0);
    release(&r, 3);
    assert_eq!(end(&r, 0).0, "passed");
    rests(&r, 4);
    let out = forced.wait_with_output().unwrap();
    // The end of its run, or already the pass of the next one.
    assert!(matches!(out.status.code(), Some(0 | 1)), "{out:?}");
}
const ENDED: &str = "SELECT count(*) FROM runs WHERE ended_at IS NOT NULL";

/// The forced run is still busy with another file when the retry ends. The
/// retry's run is newer than the forced one, so the checkpoint counts it.
#[test]
fn a_retry_before_a_forced_checkpoint_ends_leaves_it_its_verdict() {
    let r = repo(3);
    r.cli(&["run", "tests", "--wait", "30000"], 1);
    until(|| r.db().query_row(ENDED, [], |row| row.get(0)) == Ok(2));
    gate(&r, "z");
    let mut cmd = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    cmd.args(["run", "--all", "--force", "--wait", "30000"]);
    let forced = cmd.stdout(Stdio::piped()).spawn().unwrap();
    until(|| r.root.join("../started-z").exists());
    until(|| r.db().query_row(ENDED, [], |row| row.get(0)) == Ok(3));
    retry(&r, "one");
    assert_eq!(end(&r, 0).0, "passed");
    assert_eq!(began(&r), 4);
    r.put("../done-z", "");
    let out = forced.wait_with_output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(text.contains("no known failures"), "{text}");
}

/// It costs one run more, no matter how the look ends.
#[test]
fn a_retry_during_a_second_look_that_passes_costs_one_run_at_most() {
    let r = looking(1);
    retry(&r, "one");
    read(&r, 0);
    release(&r, 2);
    assert_eq!(end(&r, 0).0, "passed");
    r.cli(&["status", "--wait", "20000", X], 0);
    std::thread::sleep(std::time::Duration::from_millis(1_000));
    assert!((2..=3).contains(&began(&r)), "{}", began(&r));
}

/// The next daemon owes the look that was cut and the retry.
#[test]
fn a_stop_during_the_second_look_loses_no_retry() {
    let r = looking(2);
    retry(&r, "one");
    read(&r, 0);
    r.stop();
    release(&r, 2);
    assert!(rows(&r)[0]["end"].is_null(), "{:?}", rows(&r)[0]);
    r.cli(&["start"], 0);
    assert_eq!(end(&r, 0).0, "passed");
    r.cli(&["status", "--wait", "20000", X], 0);
    std::thread::sleep(std::time::Duration::from_millis(1_000));
    assert!((3..=4).contains(&began(&r)), "{}", began(&r));
}
