use super::{
    bootstrap::{script, target},
    scratch,
};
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
/// `dir`'s repository, but with its temporary files in `temp` and with `git`.
fn with(dir: &Path, temp: &Path, git: &Path) -> WorktreeEnv {
    WorktreeEnv::new(
        dir.into(),
        temp.into(),
        dir.into(),
        git.into(),
        None,
        [("PATH".into(), std::env::var_os("PATH").unwrap())].into(),
    )
    .unwrap()
}
/// 032-1294: the temporary folder is often on a filesystem of its own, as
/// /run/user is. Git cannot rename a pack from the repository to there.
#[cfg(target_os = "linux")]
#[test]
fn staged_content_is_sent_from_a_temporary_folder_on_another_filesystem() {
    use std::os::unix::fs::MetadataExt;
    let dir = tempfile::tempdir().unwrap();
    let temp = tempfile::tempdir_in("/dev/shm").unwrap();
    let device = |path: &Path| fs::metadata(path).unwrap().dev();
    if device(dir.path()) == device(temp.path()) {
        eprintln!("SKIPPED: /dev/shm and the temporary folder are one filesystem");
        return;
    }
    repo(dir.path());
    let env = with(dir.path(), temp.path(), Path::new("/usr/bin/git"));
    let ssh = target(dir.path());
    let packs = || {
        let packs = fs::read_dir(dir.path().join(".git/objects/pack")).unwrap();
        packs.map(|f| f.unwrap().file_name()).collect::<Vec<_>>()
    };
    let before = packs();
    // More than a pipe holds, and no text.
    let bytes: Vec<u8> = (0..200_000_u32)
        .map(|n| (n.wrapping_mul(2_654_435_761) >> 24) as u8)
        .collect();
    fs::write(dir.path().join("new"), &bytes).unwrap();
    git(&env, &["add", "new"]);
    let deadlines = BOOTSTRAP_DEADLINES;
    let sent = ensure_git_tree(&env, &ssh, "machine", deadlines, None);
    assert!(matches!(sent, Ok(GitTree::Sent { .. })), "{sent:?}");
    assert_eq!(packs(), before);
    assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 0);
    assert_eq!(
        local_git_state(&env, None).unwrap(),
        remote_git_state(&env, &ssh, "machine", deadlines, None).unwrap()
    );
    let there = std::process::Command::new("/usr/bin/git")
        .current_dir(dir.path().join("machine/root"))
        .args(["cat-file", "blob", ":new"])
        .output()
        .unwrap();
    assert!(there.stdout == bytes);
}
#[test]
fn a_pack_of_staged_content_that_git_does_not_finish_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let env = repo(dir.path());
    fs::write(dir.path().join("new"), "new").unwrap();
    git(&env, &["add", "new"]);
    let stops = |name: &str, end: &str, ms| {
        let git = dir.path().join(name);
        let body = format!(
            r#"case "$*" in *pack-objects*) echo half; {end} ;; esac
exec /usr/bin/git "$@""#
        );
        script(&git, &body);
        let env = with(dir.path(), dir.path(), &git);
        let scratch = tempfile::tempdir_in(dir.path()).unwrap();
        let staged = staged_index(&env, scratch.path(), ms, None);
        staged.err().unwrap().to_string()
    };
    let failed = stops("fails", "echo no space >&2; exit 128", 5000);
    assert!(failed.ends_with(": no space"), "{failed}");
    let late = stops("hangs", "exec sleep 60", 300);
    assert!(late.contains("did not finish within 300 ms"), "{late}");
}
#[test]
fn cache_shares_only_the_head_and_tag_set_and_a_reader_outlives_pruning() {
    use std::{io::Read, os::unix::fs::MetadataExt};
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
    let (mut held, other) = std::thread::scope(|s| {
        let a = s.spawn(|| bundle(a.path(), &first));
        let b = s.spawn(|| bundle(b.path(), &next));
        (a.join().unwrap(), b.join().unwrap())
    });
    let inode = held.metadata().unwrap().ino();
    assert_eq!(inode, other.metadata().unwrap().ino());
    // One is read halfway before the cache drops its file, the other not at all.
    let mut start = [0; 100];
    held.read_exact(&mut start).unwrap();
    let cache = tmp.path().join(".git/squeal/remote-bundles");
    for tag in ["v1", "v2", "v3"] {
        git(&env, &["tag", tag]);
        let current = state();
        assert_ne!(full_bundle_key(&current), full_bundle_key(&first));
        bundle(b.path(), &current);
    }
    let kept = fs::read_dir(cache)
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|s| s == "bundle"))
        .map(|e| e.metadata().unwrap().ino())
        .collect::<Vec<_>>();
    assert_eq!(kept.len(), 2);
    assert!(!kept.contains(&inode));
    let rest = |mut file: fs::File, mut bytes: Vec<u8>| {
        file.read_to_end(&mut bytes).unwrap();
        bytes
    };
    let whole = rest(other, Vec::new());
    assert!(whole.starts_with(b"# v2 git bundle") && whole.len() > start.len());
    assert_eq!(rest(held, start.to_vec()), whole);
    // Nothing of the cache was given another name or a copy.
    assert_eq!(fs::read_dir(a.path()).unwrap().count(), 0);
    assert_eq!(fs::read_dir(b.path()).unwrap().count(), 0);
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
