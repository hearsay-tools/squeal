//! 032-1311: the limit on the compile cache of the test hosts, in a daemon that
//! a session starts. It has no environment of its own, so it cannot say itself
//! where that folder is.
use super::*;
use std::{os::unix::fs::MetadataExt, path::Path};

/// A folder as the hosts of this user get it, with an old file of Node's.
fn old(cache: &Path) -> [PathBuf; 2] {
    let dir = cache.join("squeal/host-cache");
    let uid = fs::metadata(cache).unwrap().uid();
    let version = dir.join(format!("v20.0.0-x64-0123abcd-{uid}"));
    fs::create_dir_all(&version).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    let files = [version.join("0123abcd"), version.join("of-the-user")];
    for file in &files {
        fs::write(file, vec![1; 8192]).unwrap();
        fs::File::open(file).unwrap().sync_all().unwrap();
    }
    files
}

/// Two worktrees whose sessions have another `XDG_CACHE_HOME`, one daemon.
#[test]
fn a_launched_daemon_trims_the_folder_of_each_session() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let linked = repo.runtime.join("sibling");
    let mut add = repo.command("git");
    add.args(["worktree", "add", "--detach", "-q"]).arg(&linked);
    assert!(add.status().unwrap().success());
    let store = repo.root.join(".git/squeal");
    fs::create_dir_all(&store).unwrap();
    fs::write(store.join("host-cache-of-test"), "50 1").unwrap();
    // A third one, which no session has.
    let caches = ["one", "two", "other"].map(|name| repo.runtime.join(name));
    let files = caches.each_ref().map(|cache| {
        fs::create_dir(cache).unwrap();
        old(cache)
    });
    // The hook of a session starts the daemon, a command adds the other one.
    let [one, two, _] = caches.each_ref().map(|cache| cache.to_str().unwrap());
    let env = [("XDG_CACHE_HOME", one)];
    let hook = repo.hook_output("claude-code", "s", "session-start", "SessionStart", &env);
    assert!(hook.status.success(), "{hook:?}");
    let owner = repo.ready().1;
    let mut start = repo.cli();
    start.arg("start").env("XDG_CACHE_HOME", two);
    let start = start.current_dir(&linked).output().unwrap();
    assert!(start.status.success(), "{start:?}");
    assert_eq!(repo.ready().1, owner);
    let by = end();
    while files[..2].iter().any(|[of_node, _]| of_node.exists()) {
        assert!(Instant::now() < by, "{files:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(files.iter().all(|[_, of_the_user]| of_the_user.exists()));
    assert!(files[2][0].exists());
}
