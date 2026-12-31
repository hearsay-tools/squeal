//! The attached machine must use the same Git keeper for a new instance,
//! a claim by a second worktree, and a wake from the durable record.
use super::{config, env, executable, fake_ssh, request, servers::api};
use squeal_exec::{Call, Env, Policy, output_text};
use squeal_remote::{
    provider::{RemoteMachineProvider, record_of},
    providers::agent37::{
        Agent37Provider,
        bootstrap::local_git_state,
        bundle_cache::{full_bundle_key, shared_full_bundle},
        git_index::staged_index,
    },
};
use squeal_worktree::WorktreeEnv;
use std::{ffi::OsStr, fs, io::Read, path::Path, sync::atomic::AtomicBool, time::Duration};

fn git(e: &WorktreeEnv, args: &[&str]) -> String {
    let args = ["-c", "user.name=test", "-c", "user.email=test@example.com"]
        .into_iter()
        .chain(args.iter().copied())
        .map(OsStr::new)
        .collect::<Vec<_>>();
    let vars = e
        .vars()
        .iter()
        .map(|(k, v)| (k.as_os_str(), v.as_os_str()))
        .collect::<Vec<_>>();
    let call = Call {
        program: e.git().as_os_str(),
        args: &args,
        cwd: Some(e.root()),
        env: Env::Exact(&vars),
    };
    output_text(
        &call,
        &Policy::exec_file_sync_stdout(Duration::from_secs(8), 1024 * 1024),
    )
    .unwrap_or_else(|| panic!("git {args:?}"))
}
fn repo(root: &Path) -> WorktreeEnv {
    fake_ssh(root);
    executable(&root.join("remote-node"), "echo v99.1.2");
    let e = env(root, &[("AGENT37_API_KEY", "private")]);
    git(&e, &["init", "-q", "-b", "main"]);
    fs::write(root.join("a"), "one").unwrap();
    git(&e, &["add", "a"]);
    git(&e, &["commit", "-qm", "initial"]);
    git(&e, &["tag", "v1"]);
    e
}
const UP: &str = r#"{"id":"git1","status":"running"}"#;
#[test]
fn attached_rechecks_index_refs_and_tags_without_writing_working_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let e = repo(root);
    let (url, job) = api(vec![(201, UP), (200, UP), (200, UP)]);
    let mut c = config(&url);
    c.insert("bootstrap", "git-bundle");
    let logs = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = logs.clone();
    let log = move |line: &str| sink.lock().unwrap().push(line.to_owned());
    let mut r = request(&e);
    r.log = std::sync::Arc::new(log);
    let mut m = Agent37Provider.acquire(&r, &c).unwrap();
    let ssh = m.ssh().clone();
    assert_eq!(ssh.destination, "node@git1.agent37.app");
    let there = root
        .join("instance")
        .join(m.places().tree.as_ref().unwrap())
        .join("root");
    let remote = env(&there, &[]);
    assert!(!there.join("a").exists());
    assert_eq!(m.git_current(), Some(true));
    let calls = || fs::metadata(root.join("ssh.log")).unwrap().len();
    let before = calls();
    assert_eq!(m.sync_git(Some(&ssh), None), Some(true));
    assert_eq!(calls(), before);
    git(&e, &["commit", "-q", "--allow-empty", "-m", "second"]);
    git(&e, &["tag", "-f", "v1"]);
    git(&e, &["tag", "v2"]);
    git(&e, &["mv", "a", "odd ' $(touch marker)"]);
    fs::write(root.join("blob"), "staged only").unwrap();
    git(&e, &["add", "blob"]);
    fs::write(root.join("intent"), "").unwrap();
    git(&e, &["add", "-N", "intent"]);
    let scratch = tempfile::tempdir_in(root).unwrap();
    let staged = staged_index(&e, scratch.path(), 5000, None).unwrap();
    assert_eq!(staged.intent, "intent\n");
    assert!(staged.pack.unwrap().is_file());
    assert_eq!(m.sync_git(None, None), Some(false));
    assert_eq!(calls(), before);
    assert_eq!(
        m.sync_git(Some(&ssh), Some(&AtomicBool::new(true))),
        Some(false)
    );
    assert_eq!(calls(), before);
    crate::assert_git_retry(&mut *m, root, &logs);
    let same = || {
        assert_eq!(
            local_git_state(&e, None).unwrap(),
            local_git_state(&remote, None).unwrap()
        );
        assert_eq!(
            git(&e, &["ls-files", "-s"]),
            git(&remote, &["ls-files", "-s"])
        );
    };
    same();
    assert!(!there.join("marker").exists());
    assert!(!there.join("blob").exists());
    git(&e, &["add", "intent"]);
    assert_eq!(m.sync_git(None, None), Some(false));
    assert_eq!(m.sync_git(Some(&ssh), None), Some(true));
    same();
    git(&e, &["reset", "-q"]);
    git(&e, &["tag", "-d", "v2"]);
    git(&e, &["checkout", "-q", "--detach"]);
    let record = record_of(&*m, &r, 1, None);
    let mut attached = Agent37Provider.reattach(&record, &c, &e);
    assert_eq!(attached.git_current(), Some(false));
    attached.wake(None).unwrap();
    assert_eq!(attached.git_current(), Some(true));
    same();
    job.join().unwrap();
}
/// 032-1021. A test that looks into `.git` on the machine has to find what `HEAD`
/// says here, and that is not only the commit: a pass holds for one branch.
#[test]
fn the_machine_has_the_branch_of_a_linked_worktree_also_after_each_checkout() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let main = repo(root);
    let linked = root.join("linked");
    let add = ["worktree", "add", "-q", "-b", "side"];
    git(&main, &[&add[..], &[linked.to_str().unwrap()]].concat());
    let e = WorktreeEnv::new(
        linked.clone(),
        root.into(),
        root.into(),
        "/usr/bin/git".into(),
        None,
        main.vars().clone(),
    )
    .unwrap();
    let (url, job) = api(vec![(201, UP), (200, UP), (200, UP)]);
    let mut c = config(&url);
    c.insert("bootstrap", "git-bundle");
    let mut m = Agent37Provider.acquire(&request(&e), &c).unwrap();
    let ssh = m.ssh().clone();
    let there = root
        .join("instance")
        .join(m.places().tree.as_ref().unwrap())
        .join("root/.git/HEAD");
    let here = root.join(".git/worktrees/linked/HEAD");
    let same = |head: &str| {
        let text = fs::read_to_string(&here).unwrap();
        assert!(text.starts_with(head), "{text}");
        assert_eq!(fs::read_to_string(&there).unwrap(), text);
    };
    same("ref: refs/heads/side\n");
    for (args, head) in [
        // At the same commit, with the same files.
        (&["checkout", "-qb", "next"][..], "ref: refs/heads/next\n"),
        (&["checkout", "-q", "--detach"], ""),
        (&["checkout", "-q", "side"], "ref: refs/heads/side\n"),
    ] {
        git(&e, args);
        assert_eq!(m.sync_git(Some(&ssh), None), Some(true));
        same(head);
    }
    drop(m);
    drop(job);
}
#[test]
fn cache_shared_across_branches_never_publishes_changed_head_under_old_key() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let e = repo(root);
    let state = || local_git_state(&e, None).unwrap().unwrap();
    let first = state();
    git(&e, &["checkout", "-qb", "other"]);
    assert_eq!(full_bundle_key(&state()), full_bundle_key(&first));
    git(&e, &["commit", "--allow-empty", "-qm", "new"]);
    let scratch = tempfile::tempdir_in(root).unwrap();
    let file = shared_full_bundle(&e, &first, scratch.path(), 5000, None).unwrap();
    assert!(file.metadata().unwrap().len() > 0);
    let cache = root.join(".git/squeal/remote-bundles");
    assert!(
        !cache
            .join(format!("{}.bundle", full_bundle_key(&first)))
            .exists()
    );
    let next = state();
    assert_ne!(full_bundle_key(&next), full_bundle_key(&first));
    let bundle = || shared_full_bundle(&e, &next, scratch.path(), 5000, None).unwrap();
    let (mut held, mut content) = (bundle(), Vec::new());
    bundle().read_to_end(&mut content).unwrap();
    assert!(content.starts_with(b"# v2 git bundle"));
    for tag in ["a", "b", "c"] {
        git(&e, &["tag", tag]);
        let other = tempfile::tempdir_in(root).unwrap();
        shared_full_bundle(&e, &state(), other.path(), 5000, None).unwrap();
    }
    let mut read = Vec::new();
    held.read_to_end(&mut read).unwrap();
    assert_eq!(read, content);
}
#[test]
fn a_first_copy_cut_between_its_steps_gives_no_machine_to_run_on() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let e = repo(root);
    let (url, job) = api(vec![(201, UP), (201, UP), (204, "")]);
    let mut c = config(&url);
    c.insert("bootstrap", "git-bundle");
    drop(Agent37Provider.acquire(&request(&e), &c).unwrap());
    fs::remove_dir_all(root.join("instance")).unwrap();
    fs::remove_file(root.join("ssh")).unwrap();
    fake_ssh(root);
    let ssh = fs::read_to_string(root.join("ssh")).unwrap();
    let cut = r#"case "$2" in *"git bundle"*) echo x >> "$HOME/bundles"; [ $(wc -l < "$HOME/bundles") -lt 2 ] || exit 255 ;; esac
cd "$HOME/instance""#;
    fs::write(root.join("ssh"), ssh.replace("cd \"$HOME/instance\"", cut)).unwrap();
    git(&e, &["commit", "-q", "--allow-empty", "-m", "second"]);
    assert!(Agent37Provider.acquire(&request(&e), &c).is_err());
    assert_eq!(fs::read_to_string(root.join("bundles")).unwrap(), "x\nx\n");
    // The machine that holds the half copy is deleted again.
    assert!(job.join().unwrap()[2].starts_with("DELETE "));
}
#[test]
fn no_commit_keeps_git_capability_but_not_current() {
    let dir = tempfile::tempdir().unwrap();
    let e = env(dir.path(), &[("AGENT37_API_KEY", "private")]);
    fake_ssh(dir.path());
    executable(&dir.path().join("remote-node"), "echo v99.1.2");
    git(&e, &["init", "-q"]);
    let (url, job) = api(vec![(201, UP)]);
    let mut c = config(&url);
    c.insert("bootstrap", "git-bundle");
    let m = Agent37Provider.acquire(&request(&e), &c).unwrap();
    assert!(m.capabilities().has_git_repository);
    assert_eq!(m.git_current(), Some(false));
    job.join().unwrap();
}
#[test]
fn merge_conflict_stages_survive_claim_and_amend() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let e = repo(root);
    let (url, job) = api(vec![(201, UP), (200, UP)]);
    let mut c = config(&url);
    c.insert("bootstrap", "git-bundle");
    let mut r = request(&e);
    let first = Agent37Provider.acquire(&r, &c).unwrap();
    let record = record_of(&*first, &r, 1, None);
    r.claimed = Some(&record);
    r.worktree_id = "second";
    git(&e, &["checkout", "-qb", "other"]);
    fs::write(root.join("a"), "other\n").unwrap();
    git(&e, &["commit", "-qam", "other"]);
    git(&e, &["checkout", "-q", "main"]);
    fs::write(root.join("a"), "main\n").unwrap();
    git(&e, &["commit", "-qam", "main"]);
    git(&e, &["read-tree", "-m", "HEAD^", "HEAD", "other"]);
    assert!(!git(&e, &["ls-files", "-u"]).is_empty());
    let mut m = Agent37Provider.acquire(&r, &c).unwrap();
    assert_eq!(m.git_current(), Some(true));
    let there = root
        .join("instance")
        .join(m.places().tree.as_ref().unwrap())
        .join("root");
    let remote = env(&there, &[]);
    assert_eq!(
        git(&e, &["ls-files", "-u"]),
        git(&remote, &["ls-files", "-u"])
    );
    git(&e, &["reset", "-q"]);
    git(&e, &["commit", "-q", "--amend", "-m", "amended"]);
    let ssh = m.ssh().clone();
    assert_eq!(m.sync_git(Some(&ssh), None), Some(true));
    assert_eq!(
        git(&e, &["rev-parse", "HEAD"]),
        git(&remote, &["rev-parse", "HEAD"])
    );
    job.join().unwrap();
}
