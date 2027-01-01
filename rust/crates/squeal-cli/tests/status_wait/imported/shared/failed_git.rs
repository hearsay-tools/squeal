//! 032-1349: Git fails while CI's results are taken over, and works again later.
//! They must come then, and until then Git is asked less and less often.
use super::{
    acceptance::{elsewhere, fixture_of},
    *,
};
use squeal_ci::codec::{gzip, read_bundle};
use squeal_json::to_string;

const LOOK: &str = r#","lookAgain":{"everySeconds":1,"forSeconds":60}"#;

/// Each of these fails as long as `fail-<its name>` exists.
fn fails(r: &Repo, name: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let dir = r.home.join("bin");
    fs::create_dir(&dir).unwrap();
    let script = r#"#!/bin/sh
case "$1" in
 rev-list|ls-tree|fetch|merge-base)
    echo "$1" >> "$HOME/calls"
    echo "$*" >> "$HOME/args"
    test ! -e "$HOME/fail-$1" || exit 128;;
esac
exec /usr/bin/git "$@"
"#;
    fs::write(dir.join("git"), script).unwrap();
    fs::set_permissions(dir.join("git"), fs::Permissions::from_mode(0o755)).unwrap();
    let fail = r.home.join(format!("fail-{name}"));
    fs::write(&fail, "").unwrap();
    fail
}
fn asked(r: &Repo, name: &str) -> usize {
    calls(r).lines().filter(|l| *l == name).count()
}
/// Nothing is open any more, so nobody is asked. The results themselves can
/// bring one more look.
fn at_rest(r: &Repo) {
    std::thread::sleep(Duration::from_millis(2500));
    let n = calls(r);
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(calls(r), n);
}
/// A clone whose first look met that failure. It is counted for five seconds,
/// with pauses of 1, 2 and 4 s, and no wait holds for the next try.
fn begun(name: &str) -> (Repo, Repo, PathBuf, std::process::Child) {
    // Its one file is unknown here until its key is proven.
    let (from, r) = fixture_of(LOOK, elsewhere);
    let fail = fails(&r, name);
    let child = r.start();
    until(|| asked(&r, name) > 0);
    let began = Instant::now();
    let v = r.status(&["--wait", "20000"], 0);
    assert_eq!(v["wait"]["outcome"], "quiet", "{v:?}");
    assert!(v["wait"]["takingResults"].is_null(), "{v:?}");
    std::thread::sleep(Duration::from_secs(5).saturating_sub(began.elapsed()));
    let n = asked(&r, name);
    eprintln!("{name}: {n} in 5 s");
    // The lists of a new worktree can ask once or twice more.
    assert!(n <= 6, "{n} times");
    assert_eq!(r.status(&[], 0)["testFileCounts"]["unknown"], 1);
    (from, r, fail, child)
}
fn ends(r: &Repo, mut child: std::process::Child) {
    r.stop();
    assert!(child.wait().unwrap().success());
}

#[test]
fn the_results_come_after_a_first_fetch_that_failed() {
    let (_from, r, fail, child) = begun("fetch");
    assert_eq!(r.count("SELECT count(*) FROM imports"), 0);
    fs::remove_file(fail).unwrap();
    current(&r);
    at_rest(&r);
    ends(&r, child);
}

#[test]
fn the_results_come_after_a_walk_that_failed() {
    let (_from, r, fail, child) = begun("rev-list");
    fs::remove_file(fail).unwrap();
    current(&r);
    ends(&r, child);
}

/// CI has nothing yet, so the next listing has its time, and that passes.
#[test]
fn a_walk_that_fails_before_a_listing_is_not_asked_all_the_time() {
    let (from, remote, file) = ready(LOOK);
    let r = clone(&remote);
    let fail = fails(&r, "rev-list");
    fs::remove_file(&fail).unwrap();
    let child = r.start();
    r.has_none("before CI");
    until(|| asked(&r, "rev-list") > 1);
    fs::write(&fail, "").unwrap();
    let n = asked(&r, "rev-list");
    std::thread::sleep(Duration::from_secs(5));
    let n = asked(&r, "rev-list") - n;
    assert!((1..=5).contains(&n), "{n} times");
    from.run(&["ci", "publish", file.to_str().unwrap()], 0);
    fs::remove_file(fail).unwrap();
    current(&r);
    ends(&r, child);
}

#[test]
fn the_results_come_after_a_list_of_files_that_failed() {
    let (_from, r, fail, child) = begun("ls-tree");
    let refused = "SELECT count(*) FROM import_rekeys WHERE refused='commit'";
    assert_eq!(r.count(refused), 1);
    fs::remove_file(fail).unwrap();
    current(&r);
    assert_eq!(r.count(refused), 0);
    at_rest(&r);
    ends(&r, child);
}

/// The export of a parent had its pauses. CI then publishes the one of the
/// commit itself, which fails only once.
#[test]
fn another_export_does_not_take_over_the_pause() {
    let look = r#","lookAgain":{"everySeconds":2,"forSeconds":60}"#;
    let (from, remote, file) = ready(look);
    let bundle = read_bundle(&fs::read(file).unwrap()).unwrap();
    let text = elsewhere(&from, &bundle, to_string(&bundle));
    let parent = bundle["header"]["commit"].as_str().unwrap();
    from.git(&["commit", "--allow-empty", "-qm", "later"]);
    from.git(&["push", "-q", "origin", "HEAD"]);
    let made = from
        .cmd("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    let commit = String::from_utf8(made.stdout).unwrap();
    let commit = commit.trim();
    let publish = |of: &str| {
        let name = "squeal-results.json.gz";
        fs::write(
            from.root.join(name),
            gzip(text.replace(parent, of).as_bytes()),
        )
        .unwrap();
        from.git(&["add", "-f", name]);
        from.git(&["commit", "-qm", of]);
        from.git(&["push", "-q", "origin", &format!("HEAD:refs/squeal/{of}")]);
    };
    publish(parent);
    let r = clone(&remote);
    let fail = fails(&r, "ls-tree");
    let child = r.start();
    let listed = |of: &str| {
        let args = fs::read_to_string(r.home.join("args")).unwrap_or_default();
        let of = |l: &&str| l.starts_with("ls-tree") && l.contains(of);
        args.lines().filter(of).count()
    };
    // After 2 and 4 s. The next pause is one of 8 s.
    until(|| listed(parent) == 3);
    publish(commit);
    until(|| listed(commit) == 1);
    fs::remove_file(fail).unwrap();
    let began = Instant::now();
    until(|| r.status(&[], 0)["testFileCounts"]["current"] == 1);
    let took = began.elapsed();
    assert!(took < Duration::from_secs(6), "{took:?}");
    ends(&r, child);
}

/// The next try can meet another failure, before it knows what to ask for.
#[test]
fn a_try_that_fails_before_the_fetch_is_not_the_last() {
    let (_from, r, fail, child) = begun("fetch");
    let other = r.home.join("fail-merge-base");
    fs::write(&other, "").unwrap();
    fs::remove_file(fail).unwrap();
    let n = asked(&r, "merge-base");
    until(|| asked(&r, "merge-base") > n);
    std::thread::sleep(Duration::from_millis(300));
    fs::remove_file(other).unwrap();
    current(&r);
    ends(&r, child);
}

/// A pause is for those who tried. It can be ten minutes long.
#[test]
fn a_new_worktree_does_not_wait_for_the_pause_of_another() {
    let look = r#","lookAgain":{"everySeconds":300,"forSeconds":600}"#;
    let (_from, r) = fixture_of(look, elsewhere);
    let fail = fails(&r, "fetch");
    let child = r.start();
    until(|| asked(&r, "fetch") == 1);
    r.status(&["--wait", "20000"], 0);
    fs::remove_file(fail).unwrap();
    let peer = r.peer();
    peer.run(&["start"], 0);
    until(|| peer.status(&[], 0)["testFileCounts"]["current"] == 1);
    assert_eq!(asked(&r, "fetch"), 2);
    ends(&r, child);
}
