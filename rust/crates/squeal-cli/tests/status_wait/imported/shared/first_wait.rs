//! 032-1344: a wait without names, right after the start of a fresh worktree.
//! CI's results come a moment after the first listing, and until then each file
//! is unknown. Nothing else would tell an agent that they are still to come.
use super::*;

/// As long as `git ls-remote` takes here. No wait meets the results by chance.
const SLOW: &str = "sleep 1.5";

/// `squeal start`, and the wait at once.
fn begin(r: &Repo) {
    r.run(&["start"], 0);
}
fn counts(v: &Value) -> (i64, i64) {
    let n = |k: &str| v["testFileCounts"][k].as_i64().unwrap();
    (n("current"), n("unknown"))
}
#[track_caller]
fn waits_for_all(r: &Repo) {
    let began = Instant::now();
    let v = r.status(&["--wait", "20000"], 0);
    assert_eq!(counts(&v), (1, 0), "{v:?}");
    assert_eq!(v["wait"]["outcome"], "quiet", "{v:?}");
    assert!(v["wait"]["nothingRunsByItself"].is_null(), "{v:?}");
    assert!(began.elapsed() < Duration::from_secs(10), "{v:?}");
    assert_eq!(r.count(RUNS), 0);
}

#[test]
fn the_first_wait_of_a_worktree_has_the_results_of_ci() {
    let (_from, remote) = publish();
    let r = clone(&remote);
    trace(&r, SLOW);
    begin(&r);
    waits_for_all(&r);
    // Only the first take of a daemon holds a wait, and only what is unknown.
    fs::write(r.home.join("calls"), "").unwrap();
    let began = Instant::now();
    waits_for_all(&r);
    assert!(began.elapsed() < Duration::from_millis(1500));
    assert_eq!(calls(&r), "");
    r.stop();
}

#[test]
fn the_first_wait_beside_a_machine_has_the_results_of_ci() {
    let (_from, remote) = publish();
    let r = clone(&remote);
    trace(&r, SLOW);
    let path = crate::daemon::remote::configure(&r.root, &r.home, "local");
    let pools = r.home.join(".config/squeal/pools.json");
    let text = fs::read_to_string(&pools).unwrap();
    let eager = text.replace("on-demand", "eager");
    assert_ne!(text, eager);
    fs::write(&pools, eager).unwrap();
    let mut start = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    let mut dirs = r.home.join("bin").into_os_string();
    dirs.push(":");
    dirs.push(path);
    let out = start.env("PATH", dirs).arg("start").output().unwrap();
    assert!(out.status.success(), "{out:?}");
    waits_for_all(&r);
    assert!(r.home.join("ssh.log").exists());
    r.stop();
}

#[test]
fn the_first_wait_after_an_import_by_hand_has_its_results() {
    let (from, file) = donor("");
    let r = clone(&from.root);
    r.run(&["import", file.to_str().unwrap()], 0);
    begin(&r);
    waits_for_all(&r);
    r.stop();
}

/// CI has nothing for this commit. Once that is known nothing more is to come.
#[test]
fn a_first_wait_ends_when_ci_has_no_results() {
    let (_from, remote, _) = ready("");
    let r = clone(&remote);
    trace(&r, SLOW);
    begin(&r);
    let v = r.status(&["--wait", "20000"], 0);
    assert!(calls(&r).contains("ls-remote"));
    assert_eq!(counts(&v), (0, 1), "{v:?}");
    assert_eq!(v["wait"]["outcome"], "quiet", "{v:?}");
    assert_eq!(v["wait"]["nothingRunsByItself"].as_bool(), Some(true));
    assert!(v["wait"]["waitedMs"].as_i64() < Some(10_000), "{v:?}");
    r.stop();
}

/// Its own limit ends a wait, with stable's exit code. The text says what is open.
#[test]
fn a_first_wait_says_at_its_limit_that_results_are_to_come() {
    let (_from, remote) = publish();
    let r = clone(&remote);
    trace(&r, "exec sleep 60");
    begin(&r);
    let v = r.status(&["--wait", "1500"], 0);
    assert_eq!(counts(&v), (0, 1), "{v:?}");
    assert_eq!(v["wait"]["outcome"], "timeout", "{v:?}");
    assert_eq!(v["wait"]["takingResults"].as_bool(), Some(true), "{v:?}");
    assert!(v["wait"]["waitedMs"].as_i64() < Some(2500), "{v:?}");
    let text = r.run(&["status", "--wait", "500"], 0);
    let line = "CI's results for this worktree are still being fetched";
    assert!(text.contains(line), "{text}");
    // No other command waits for the network.
    let began = Instant::now();
    assert_eq!(counts(&r.status(&[], 0)), (0, 1));
    assert!(began.elapsed() < Duration::from_millis(1000));
    // Git is given up after 5 s, and then nothing holds a wait.
    let v = r.status(&["--wait", "20000"], 0);
    assert_eq!(v["wait"]["outcome"], "quiet", "{v:?}");
    r.stop();
}

/// A failure of an edit does not wait for the network.
#[test]
fn news_ends_a_first_wait_while_results_are_to_come() {
    let (_from, remote) = publish();
    let r = clone(&remote);
    trace(&r, "exec sleep 60");
    begin(&r);
    r.has_none("while listing");
    let text = "import test from 'node:test'; test('one',()=>{throw Error('edit')});";
    fs::write(r.root.join("x.test.mjs"), text).unwrap();
    let v = r.status(&["--wait", "20000"], 0);
    assert_eq!(v["wait"]["outcome"], "news", "{v:?}");
    assert!(v["wait"]["waitedMs"].as_i64() < Some(4000), "{v:?}");
    assert!(calls(&r).contains("ls-remote"));
    r.stop();
}

/// Two files without a result here, and a fetch of CI's that hangs.
fn two_files() -> (Repo, Repo) {
    let (from, remote) = publish();
    fs::write(from.root.join("y.test.mjs"), TEST).unwrap();
    from.git(&["add", "y.test.mjs"]);
    from.git(&["commit", "-qm", "two"]);
    from.git(&["push", "-q", "origin", "HEAD"]);
    let r = clone(&remote);
    let hangs = r#"test "$1" != fetch || { echo $$ > "$HOME/pid"; exec sleep 60; }"#;
    trace(&r, hangs);
    begin(&r);
    until(|| r.home.join("pid").exists());
    (from, r)
}
fn fails(r: &Repo) {
    let text = "import test from 'node:test'; test('one',()=>{throw Error('edit')});";
    fs::write(r.root.join("x.test.mjs"), text).unwrap();
}
fn failures(v: &Value) -> usize {
    v["knownFailures"].as_array().unwrap().len()
}
/// It told the failure, and CI's results are still being fetched.
#[track_caller]
fn told_while_fetching(r: &Repo, v: &Value) {
    assert_eq!((failures(v), counts(v)), (1, (1, 1)), "{v:?}");
    assert_eq!(v["wait"]["outcome"], "quiet", "{v:?}");
    let pid = fs::read_to_string(r.home.join("pid")).unwrap();
    let alive = r.cmd("kill").args(["-0", pid.trim()]).output().unwrap();
    assert!(alive.status.success(), "the wait outlived the fetch: {v:?}");
}

#[test]
fn a_known_failure_is_told_while_another_file_waits_for_ci() {
    let (_from, r) = two_files();
    fails(&r);
    until(|| failures(&r.status(&[], 0)) == 1);
    let v = r.status(&["--wait", "20000"], 0);
    told_while_fetching(&r, &v);
    assert!(v["wait"]["waitedMs"].as_i64() < Some(1000), "{v:?}");
    r.stop();
}

#[test]
fn a_failure_that_comes_in_a_first_wait_ends_it() {
    let (_from, r) = two_files();
    let v = std::thread::scope(|s| {
        let wait = s.spawn(|| r.status(&["--wait", "20000"], 0));
        std::thread::sleep(Duration::from_millis(600));
        assert!(!wait.is_finished());
        fails(&r);
        wait.join().unwrap()
    });
    told_while_fetching(&r, &v);
    r.stop();
}
