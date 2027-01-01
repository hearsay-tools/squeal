//! 032-1120: one real publisher and a fresh lookup-only clone.
use super::*;
mod acceptance;
mod again;
mod failed_git;
mod first_wait;
mod refused;

pub(super) fn publish() -> (Repo, PathBuf) {
    let (from, remote, file) = ready("");
    from.run(&["ci", "publish", file.to_str().unwrap()], 0);
    (from, remote)
}
fn ready(again: &str) -> (Repo, PathBuf, PathBuf) {
    let (from, file) = donor(&format!(r#","shared":{{"ref":"refs/squeal"{again}}}"#));
    remote(from, file)
}
fn remote(from: Repo, file: PathBuf) -> (Repo, PathBuf, PathBuf) {
    let remote = from.home.join("remote.git");
    let out = from
        .cmd("git")
        .args(["clone", "-q", "--bare"])
        .args([&from.root, &remote])
        .status();
    assert!(out.unwrap().success());
    from.git(&["remote", "add", "origin", remote.to_str().unwrap()]);
    from.git(&["fetch", "-q", "origin"]);
    from.git(&["remote", "set-head", "origin", "--auto"]);
    (from, remote, file)
}

#[test]
fn shared_ref_counts_on_a_fresh_clone_without_a_run() {
    let (_from, remote) = publish();
    let r = clone(&remote);
    let mut child = r.start();
    current(&r);
    let files = states(&r);
    assert_eq!(files.len(), 4);
    r.stop();
    assert!(child.wait().unwrap().success());
    let stable = clone(&remote);
    stable.stable(&["start"]);
    until(|| states(&stable).len() == files.len());
    assert_eq!(states(&stable), files);
    assert_eq!(stable.count(RUNS), 0);
    stable.stable(&["stop"]);
}

fn states(r: &Repo) -> Vec<(String, String, String)> {
    let sql = "SELECT c.test_path,c.full_name,s.outcome FROM known_states s
               JOIN checks c ON c.id=s.check_id WHERE s.validity='current'
               ORDER BY c.test_path,c.full_name";
    r.store()
        .prepare(sql)
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}
#[track_caller]
fn until(ready: impl FnMut() -> bool) {
    within(20, ready);
}
#[track_caller]
fn within(seconds: u64, mut ready: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(seconds);
    while !ready() {
        assert!(Instant::now() < end, "reader did not settle");
        std::thread::sleep(Duration::from_millis(50));
    }
}
fn current(r: &Repo) {
    until(|| r.status(&["--full"], 0)["testFileCounts"]["current"] == 1);
    let s = r.status(&["--full"], 0);
    assert_eq!(s["imports"][0]["currentFiles"], 1, "{s:?}");
    assert_eq!(s["imports"][0]["currentResults"], 4);
    assert_eq!(r.count(RUNS), 0);
}

fn trace(r: &Repo, before: &str) {
    use std::os::unix::fs::PermissionsExt;
    let dir = r.home.join("bin");
    fs::create_dir(&dir).unwrap();
    let git = dir.join("git");
    let script = format!(
        r#"#!/bin/sh
case "$1" in
 ls-remote|fetch)
    test "$GIT_TERMINAL_PROMPT" = 0 || exit 55
    case "$GIT_SSH_COMMAND" in *BatchMode=yes*ConnectTimeout=3*) ;; *) exit 56;; esac
    echo "$1" >> "$HOME/calls"
    {before}
    ;;
esac
exec /usr/bin/git "$@"
"#
    );
    fs::write(&git, script).unwrap();
    fs::set_permissions(git, fs::Permissions::from_mode(0o755)).unwrap();
}
fn calls(r: &Repo) -> String {
    fs::read_to_string(r.home.join("calls")).unwrap_or_default()
}

#[test]
fn one_fetch_for_two_worktrees_and_a_restart() {
    let (_from, remote) = publish();
    let r = clone(&remote);
    trace(&r, "");
    let peer = r.peer();
    let mut child = r.start();
    peer.run(&["start"], 0);
    current(&r);
    until(|| r.count("SELECT count(DISTINCT worktree_id) FROM import_rekeys") == 2);
    until(|| peer.status(&[], 0)["testFileCounts"]["current"] == 1);
    assert_eq!(calls(&r), "ls-remote\nfetch\n");
    r.stop();
    assert!(child.wait().unwrap().success());
    fs::rename(&remote, remote.with_extension("offline")).unwrap();
    let mut child = r.start();
    current(&r);
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(calls(&r), "ls-remote\nfetch\n");
    assert_eq!(r.count(RUNS), 0);
    r.stop();
    assert!(child.wait().unwrap().success());
}

#[test]
fn looks_again_when_ci_publishes_late() {
    let (from, remote, file) = ready(r#", "lookAgain":{"everySeconds":1,"forSeconds":10}"#);
    let r = clone(&remote);
    trace(&r, "");
    let mut child = r.start();
    until(|| calls(&r).contains("ls-remote"));
    r.has_none("before CI");
    std::thread::sleep(Duration::from_millis(150));
    from.run(&["ci", "publish", file.to_str().unwrap()], 0);
    current(&r);
    assert!(calls(&r).matches("ls-remote").count() >= 2);
    r.stop();
    assert!(child.wait().unwrap().success());
}
#[test]
fn a_stalled_list_neither_blocks_the_engine_nor_outlives_it() {
    let (_from, remote) = publish();
    let r = clone(&remote);
    trace(&r, "echo $$ > \"$HOME/pid\"; exec sleep 60");
    let mut child = r.start();
    until(|| r.home.join("pid").exists());
    r.has_none("while listing");
    r.stop();
    assert!(child.wait().unwrap().success());
    let pid = fs::read_to_string(r.home.join("pid")).unwrap();
    assert!(
        !r.cmd("kill")
            .args(["-0", pid.trim()])
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[test]
fn fallback_to_the_nearest_parent_even_without_a_local_remote_head() {
    let (from, remote) = publish();
    from.git(&["commit", "--allow-empty", "-qm", "late CI"]);
    from.git(&["push", "-q", "origin", "HEAD"]);
    let r = clone(&remote);
    r.git(&["remote", "set-head", "origin", "--delete"]);
    trace(&r, "");
    let mut child = r.start();
    current(&r);
    assert_eq!(calls(&r), "ls-remote\nls-remote\nfetch\n");
    assert!(!r.root.join(".git/FETCH_HEAD").exists());
    assert!(!r.root.join(".git/refs/remotes/origin/HEAD").exists());
    r.stop();
    assert!(child.wait().unwrap().success());
}

#[test]
fn no_network_without_a_shared_ref() {
    let (from, _) = donor("");
    let r = clone(&from.root);
    trace(&r, "");
    let mut child = r.start();
    r.has_none("disabled");
    r.run(&["run", "--all", "--wait"], 0);
    r.stop();
    assert!(child.wait().unwrap().success());
    assert_eq!(calls(&r), "");
}

#[test]
fn relisting_only_reproves_changed_lists() {
    let (from, _) = donor(r#","shared":{"ref":"refs/squeal"}"#);
    fs::write(from.root.join("y.test.mjs"), TEST).unwrap();
    fs::write(from.root.join("another.mjs"), "export default 1;").unwrap();
    from.git(&["add", "y.test.mjs", "another.mjs"]);
    from.git(&["commit", "-qm", "both"]);
    let mut child = from.start();
    from.run(&["run", "--all", "--wait"], 0);
    from.stop();
    assert!(child.wait().unwrap().success());
    let file = from.home.join("both.gz");
    from.run(&["export", "--out", file.to_str().unwrap()], 0);
    let (from, remote, file) = remote(from, file);
    from.run(&["ci", "publish", file.to_str().unwrap()], 0);
    let r = clone(&remote);
    let mut child = r.start();
    until(|| r.status(&[], 0)["testFileCounts"]["current"] == 2);
    let list = || -> String {
        r.store()
            .query_row(
                "SELECT list FROM import_rekeys WHERE path='x.test.mjs'",
                [],
                |row| row.get(0),
            )
            .unwrap()
    };
    let old = list();
    // Mark the previous comparison. Replacing it, even with an equal proof,
    // means paying to re-prove the other 2,591 files for a one-file edit.
    r.store()
        .execute(
            "UPDATE import_rekeys SET observed='previous' WHERE path='y.test.mjs'",
            [],
        )
        .unwrap();
    fs::write(
        r.root.join("x.test.mjs"),
        format!("import './another.mjs';\n{TEST}"),
    )
    .unwrap();
    // CI's result cannot win while it is edited, so its take rests (032-1331).
    within(60, || list() != old);
    assert_eq!(
        r.count("SELECT count(*) FROM import_rekeys WHERE observed='previous'"),
        1
    );
    r.stop();
    assert!(child.wait().unwrap().success());
}

#[test]
fn damage_first_seen_writing_import_rekeys_stops_the_daemon_and_recovers() {
    use std::{os::unix::fs::FileExt, time::SystemTime};
    let (from, remote, file) = ready("");
    let r = clone(&remote);
    let mut child = r.start();
    r.has_none("before publication");
    r.stop();
    assert!(child.wait().unwrap().success());

    // No earlier import to reuse, and no daily check to discover this page.
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    r.store()
        .execute(
            "INSERT OR REPLACE INTO meta VALUES ('store.full-check',?)",
            [now.to_string()],
        )
        .unwrap();
    let page = r.count("SELECT rootpage FROM sqlite_schema WHERE name='import_rekeys'");
    let path = r.root.join(".git/squeal/store.sqlite");
    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .write_all_at(&[0; 4096], 4096 * (page as u64 - 1))
        .unwrap();
    from.run(&["ci", "publish", file.to_str().unwrap()], 0);
    let mut child = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["daemon", "."])
        .spawn()
        .unwrap();
    let mark = path.with_extension("sqlite.check-failed");
    let refused = "SELECT count(*) FROM meta WHERE key LIKE 'notes.%'
                   AND value LIKE '%refused refs/squeal/%'";
    until(|| mark.exists() || r.count(refused) != 0);
    let pending = "SELECT count(*) FROM meta WHERE key LIKE 'importing:%'";
    assert_eq!(r.count(pending), 1);
    assert!(mark.exists(), "import refused but store damage not marked");
    assert!(fs::read_to_string(&mark).unwrap().contains("daemon"));
    until(|| child.try_wait().unwrap().is_some());

    let mut child = r.start();
    current(&r);
    assert!(!mark.exists());
    assert_eq!(
        r.count("SELECT count(*) FROM meta WHERE key='store.recovered'"),
        1
    );
    assert_eq!(r.count(pending), 0);
    r.stop();
    assert!(child.wait().unwrap().success());
}
