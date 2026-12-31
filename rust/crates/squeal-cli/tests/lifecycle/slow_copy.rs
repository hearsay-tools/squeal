//! 032-1037: the first start after the switch from the stable release copies
//! what that release proved. It says so before, and a copy that goes on for
//! longer than a start waits for anything else is no failure.
use super::busy_store::Writing;
use super::*;
use std::{io::BufRead, thread};

/// More files than are copied while this test takes the store back.
const FILES: i64 = 4000;
/// The wait of a start that sees nothing move.
const LIMIT: Duration = Duration::from_secs(30);
const HELD: Duration = Duration::from_secs(9);
const LINE: &str = "taking over the results of the stable release";

/// The store as the stable release leaves it: keys, and no record of ours.
fn switched() -> Repo {
    let r = Repo::new();
    r.run(&["start"], 0);
    r.run(&["stop"], 0);
    let db = r.db();
    db.execute("DELETE FROM meta WHERE key LIKE 'dev.%'", [])
        .unwrap();
    db.execute(
        "WITH RECURSIVE i(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM i WHERE n<?2)
         INSERT INTO main.test_file_keys(worktree_id,project,path,key,revision)
         SELECT ?1,'p',printf('f%05d.test.js',n),'k',0 FROM i",
        (&r.id, FILES),
    )
    .unwrap();
    r
}

/// How many files the copy has looked at. `None` before it and after it.
fn copied(r: &Repo) -> Option<i64> {
    let sql = "SELECT CAST(value AS INTEGER) FROM meta WHERE key=?";
    r.db()
        .query_row(sql, [format!("dev.ledger.{}.copying", r.id)], |row| {
            row.get(0)
        })
        .ok()
}

#[test]
fn a_start_says_that_it_copies_and_waits_as_long_as_the_copy_moves() {
    let r = switched();
    let mut start = r.cli();
    start.arg("start").stdout(Stdio::piped());
    let start = start.stderr(Stdio::piped()).spawn().unwrap();
    let began = Instant::now();
    let mut seen = 0;
    // Another process writes for 9 s, again and again. A few files are copied
    // in between, so the copy moves all the time.
    while began.elapsed() < LIMIT + HELD / 2 {
        let end = Instant::now() + LIMIT;
        while copied(&r).is_none_or(|n| n <= seen) {
            assert!(Instant::now() < end, "the copy does not move: {seen}");
            thread::sleep(Duration::from_millis(1));
        }
        let writing = Writing::to(&r, "store.sqlite");
        seen = copied(&r).expect("the copy ended before the test did");
        thread::sleep(HELD);
        drop(writing);
    }
    let out = start.wait_with_output().unwrap();
    assert!(out.status.success(), "after {seen} files: {out:?}");
    assert_eq!(copied(&r), None);
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(err.matches(LINE).count(), 1, "{err}");
}

/// SIGKILL for the daemon that this test started.
fn kill(r: &Repo) {
    let end = Instant::now() + Duration::from_secs(5);
    let layout = r.layout().unwrap();
    let owner = socket::ping(&layout, end).unwrap();
    let stats = socket::call(&layout, &owner, &Request::Stats, end);
    let pid = stats.unwrap().unwrap()["pid"].as_i64().unwrap();
    let kill = Command::new("kill")
        .args(["-KILL", &pid.to_string()])
        .status();
    assert!(kill.unwrap().success());
}

/// The daemon ends in the middle of the copy. The start says so at once.
#[test]
fn a_daemon_that_ends_during_the_copy_is_told_at_once() {
    let r = switched();
    let mut start = r.cli();
    start.arg("start").stdout(Stdio::piped());
    let start = start.stderr(Stdio::piped()).spawn().unwrap();
    let end = Instant::now() + LIMIT;
    while copied(&r).is_none_or(|n| n == 0) {
        assert!(Instant::now() < end, "no copy begins");
        thread::sleep(Duration::from_millis(1));
    }
    let writing = Writing::to(&r, "store.sqlite");
    assert!(copied(&r).is_some(), "the copy ended before the test did");
    kill(&r);
    let began = Instant::now();
    let out = start.wait_with_output().unwrap();
    assert!(began.elapsed() < LIMIT / 3, "{:?}", began.elapsed());
    drop(writing);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(err.contains("no daemon could be reached"), "{err}");
}

#[test]
fn the_line_comes_before_the_copy_and_only_once_for_a_worktree() {
    let r = switched();
    // Nothing can be copied, and no daemon can even start.
    let writing = Writing::to(&r, "store.sqlite");
    let mut start = r.cli();
    start.arg("start").stdout(Stdio::null());
    let mut start = start.stderr(Stdio::piped()).spawn().unwrap();
    let mut err = std::io::BufReader::new(start.stderr.take().unwrap());
    let mut line = String::new();
    err.read_line(&mut line).unwrap();
    assert!(line.contains(LINE), "{line}");
    assert!(line.contains(r.root.to_str().unwrap()), "{line}");
    assert_eq!(copied(&r), None);
    drop(writing);
    assert!(start.wait().unwrap().success());
    for again in [&["start"][..], &["stop"], &["start"]] {
        let out = r.run(again, 0);
        let err = String::from_utf8(out.stderr).unwrap();
        assert!(!err.contains(LINE), "{again:?} {err}");
    }
}

/// A clone that the stable release never served has nothing to take over.
#[test]
fn a_first_start_without_the_stable_release_says_nothing_of_a_copy() {
    let r = Repo::new();
    let out = r.run(&["start"], 0);
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(!err.contains(LINE), "{err}");
}
