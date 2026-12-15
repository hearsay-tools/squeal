use super::{bootstrap::target, scratch};
use squeal_remote::providers::bootstrap::*;
use squeal_worktree::WorktreeEnv;
use std::{fs, path::Path};
fn git(env: &WorktreeEnv, args: &[&str]) {
    let status = env
        .command(env.git())
        .unwrap()
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "{args:?}");
}
fn repo(path: &Path) -> WorktreeEnv {
    let env = scratch(path);
    git(&env, &["init", "-q"]);
    fs::write(path.join("a"), "one").unwrap();
    git(&env, &["add", "a"]);
    git(&env, &["commit", "-qm", "one"]);
    env
}
#[test]
fn sync_only_git_including_tags_staged_rename_and_intent() {
    let dir = tempfile::tempdir().unwrap();
    let env = repo(dir.path());
    let ssh = target(dir.path());
    let deadlines = BOOTSTRAP_DEADLINES;
    let sync = || ensure_git_tree(&env, &ssh, "remote tree", deadlines, None).unwrap();
    assert!(matches!(sync(), GitTree::Sent { .. }));
    assert!(matches!(sync(), GitTree::Present { .. }));
    let root = dir.path().join("remote tree/root");
    assert!(!root.join("a").exists());
    git(&env, &["mv", "a", "b b"]);
    fs::write(dir.path().join("intent"), "content").unwrap();
    git(&env, &["add", "-N", "intent"]);
    assert!(matches!(sync(), GitTree::Sent { .. }));
    assert!(matches!(sync(), GitTree::Present { .. }));
    assert!(!root.join("b b").exists());
    git(&env, &["commit", "-qm", "two"]);
    git(&env, &["tag", "v2"]);
    assert!(matches!(sync(), GitTree::Sent { .. }));
    assert!(matches!(sync(), GitTree::Present { .. }));
    assert_eq!(
        local_git_state(&env, None).unwrap(),
        remote_git_state(&env, &ssh, "remote tree", deadlines, None).unwrap()
    );
}
#[test]
fn cache_shares_only_the_head_and_tag_set_and_pins_across_pruning() {
    use std::os::unix::fs::MetadataExt;
    let tmp = tempfile::tempdir().unwrap();
    let env = repo(tmp.path());
    let state = || local_git_state(&env, None).unwrap().unwrap();
    let first = state();
    git(&env, &["checkout", "-qb", "other"]);
    let next = state();
    assert_ne!(first.key, next.key);
    assert_eq!(full_bundle_key(&first), full_bundle_key(&next));
    let a = tempfile::tempdir_in(tmp.path()).unwrap();
    let b = tempfile::tempdir_in(tmp.path()).unwrap();
    let bundle =
        |dir: &Path, state: &GitState| shared_full_bundle(&env, state, dir, 5000, None).unwrap();
    let (a_path, b_path) = std::thread::scope(|s| {
        let a = s.spawn(|| bundle(a.path(), &first));
        let b = s.spawn(|| bundle(b.path(), &next));
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_eq!(
        fs::metadata(&a_path).unwrap().ino(),
        fs::metadata(&b_path).unwrap().ino()
    );
    let cache = tmp.path().join(".git/squeal/remote-bundles");
    for tag in ["v1", "v2", "v3"] {
        git(&env, &["tag", tag]);
        let current = state();
        assert_ne!(full_bundle_key(&current), full_bundle_key(&first));
        bundle(b.path(), &current);
    }
    let count = fs::read_dir(cache)
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|s| s == "bundle"))
        .count();
    assert_eq!(count, 2);
    assert!(fs::read(a_path).unwrap().starts_with(b"# v2 git bundle"));
}
#[test]
fn cancellation_while_waiting_does_not_leak_the_sqlite_lock() {
    use std::{
        sync::atomic::{AtomicBool, Ordering},
        time::Duration,
    };
    let tmp = tempfile::tempdir().unwrap();
    let env = repo(tmp.path());
    let state = local_git_state(&env, None).unwrap().unwrap();
    let cache = tmp.path().join(".git/squeal/remote-bundles");
    fs::create_dir_all(&cache).unwrap();
    let path = cache.join("bundle.lock.sqlite");
    let held = rusqlite::Connection::open(&path).unwrap();
    held.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let stop = AtomicBool::new(false);
    std::thread::scope(|s| {
        let child = s.spawn(|| shared_full_bundle(&env, &state, tmp.path(), 5000, Some(&stop)));
        std::thread::sleep(Duration::from_millis(100));
        stop.store(true, Ordering::Release);
        drop(held);
        assert!(child.join().unwrap().unwrap_err().is::<BootstrapAborted>());
    });
    let db = rusqlite::Connection::open(path).unwrap();
    db.busy_timeout(Duration::ZERO).unwrap();
    db.execute_batch("BEGIN EXCLUSIVE").unwrap();
}
#[test]
fn keeper_invalidates_without_transport_and_resyncs() {
    use squeal_remote::provider::RemotePlaces;
    let dir = tempfile::tempdir().unwrap();
    let env = repo(dir.path());
    let ssh = target(dir.path());
    let p = RemotePlaces {
        tree: Some("cached".into()),
        ..Default::default()
    };
    let mut keeper = git_keeper(git_place(&p, &env, BOOTSTRAP_DEADLINES), None);
    assert!(!keeper.current());
    assert!(keeper.sync(Some(&ssh), None, &|_| {}));
    git(&env, &["tag", "v1"]);
    assert!(!keeper.sync(None, None, &|_| {}));
    assert!(keeper.sync(Some(&ssh), None, &|_| {}));
    assert!(keeper.sync(None, None, &|_| panic!("no ssh for a current state")));
}
