//! 032-1216: the first copy to a machine packs the whole history once per
//! repository, not once per commit, and never leaves another repository there.
use super::bootstrap::{script, target};
use squeal_remote::{provider::SshTarget, providers::bootstrap::*};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// A repository whose git calls are logged, and machines that count their bytes.
struct Repo {
    dir: tempfile::TempDir,
    ssh: SshTarget,
}
impl Repo {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let ssh = target(dir.path());
        script(
            &dir.path().join("git"),
            r#"echo "$*" >> "$HOME/git.log"
exec /usr/bin/git "$@""#,
        );
        // With a file "cut", the connection is lost at the second bundle, with
        // a file "half" in the middle of one.
        script(
            ssh.ssh.as_ref().unwrap(),
            r#"cd "$HOME" || exit 1
for last do :; done
case "$last" in *"git bundle"*)
  if [ -f half ]; then head -c 1000000 > half; exit 255; fi
  if [ -f cut ]; then echo x >> cut; [ $(wc -l < cut) -lt 2 ] || exit 255; fi ;;
esac
exec /bin/sh -c "$last""#,
        );
        fs::create_dir(dir.path().join("main")).unwrap();
        let repo = Self { dir, ssh };
        repo.git("main", &["init", "-q", "-b", "main"]);
        repo.commit("main", "one");
        repo.git("main", &["tag", "v1"]);
        repo
    }
    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }
    fn env(&self, tree: &str) -> WorktreeEnv {
        self.env_with(tree, self.dir.path())
    }
    fn env_with(&self, tree: &str, temp: &Path) -> WorktreeEnv {
        let home = self.dir.path();
        WorktreeEnv::new(
            self.path(tree),
            temp.into(),
            home.into(),
            self.path("git"),
            None,
            [
                ("PATH".into(), std::env::var_os("PATH").unwrap()),
                ("HOME".into(), home.into()),
            ]
            .into(),
        )
        .unwrap()
    }
    fn git(&self, tree: &str, args: &[&str]) -> String {
        out(&self.path(tree), args)
    }
    fn commit(&self, tree: &str, text: &str) {
        fs::write(self.path(tree).join(text), text).unwrap();
        self.git(tree, &["add", "."]);
        self.git(tree, &["commit", "-qm", text]);
    }
    /// A commit that no pack makes smaller.
    fn commit_noise(&self, tree: &str, text: &str, bytes: usize) {
        let mut x = 1u64;
        let noise = (0..bytes / 8)
            .flat_map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x.to_le_bytes()
            })
            .collect::<Vec<_>>();
        fs::write(self.path(tree).join("noise"), noise).unwrap();
        self.commit(tree, text);
    }
    fn worktree(&self, name: &str) {
        let path = self.path(name);
        self.git(
            "main",
            &["worktree", "add", "-qb", name, path.to_str().unwrap()],
        );
        self.commit(name, name);
    }
    fn try_copy(
        &self,
        tree: &str,
        machine: &str,
    ) -> squeal_remote::provider::MachineResult<GitTree> {
        let deadlines = BootstrapDeadlines {
            bundle_ms: 20_000,
            ..BOOTSTRAP_DEADLINES
        };
        ensure_git_tree(&self.env(tree), &self.ssh, machine, deadlines, None)
    }
    fn copy(&self, tree: &str, machine: &str) -> GitTree {
        self.try_copy(tree, machine).unwrap()
    }
    /// What git tells there about where HEAD was, and each file of the
    /// repository that is no object. Times are left out.
    fn told(&self, machine: &str) -> String {
        let root = self.path(machine).join("root");
        let mut told = String::new();
        for args in [
            &["reflog", "show", "--all"][..],
            &["log", "--reflog", "--format=%H %s"],
            &["rev-parse", "--verify", "HEAD@{1}"],
            &["rev-parse", "--verify", "ORIG_HEAD"],
            &["for-each-ref"],
            &["log", "--all", "--format=%H"],
        ] {
            let out = Command::new("/usr/bin/git")
                .current_dir(&root)
                .args(args)
                .output()
                .unwrap();
            told.push_str(&format!("{args:?}: {out:?}\n"));
        }
        let mut dirs = vec![root.join(".git")];
        let mut files = Vec::new();
        while let Some(dir) = dirs.pop() {
            for f in fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
                if f.is_dir() && !f.ends_with(".git/objects") {
                    dirs.push(f);
                } else if f.is_file() {
                    files.push(f);
                }
            }
        }
        files.sort();
        for f in files {
            told.push_str(&format!("{}\n", f.strip_prefix(&root).unwrap().display()));
        }
        let mut beside = fs::read_dir(self.path(machine))
            .unwrap()
            .map(|f| f.unwrap().file_name())
            .collect::<Vec<_>>();
        beside.sort();
        told + &format!("{beside:?}")
    }
    /// The machine has HEAD, branch, tags and index of the worktree, with their history.
    fn copied(&self, tree: &str, machine: &str) {
        let sent = self.copy(tree, machine);
        let here = local_git_state(&self.env(tree), None).unwrap();
        assert_eq!(sent.state(), here.as_ref(), "{sent:?}");
        let there = format!("{machine}/root");
        assert_eq!(local_git_state(&self.env(&there), None).unwrap(), here);
        let all = ["rev-list", "--objects", "HEAD", "--tags"];
        let sorted = |s: String| {
            let mut lines = s.lines().map(String::from).collect::<Vec<_>>();
            lines.sort();
            lines
        };
        assert_eq!(sorted(self.git(&there, &all)), sorted(self.git(tree, &all)));
    }
    fn full_packs(&self) -> usize {
        fs::read_to_string(self.path("git.log"))
            .unwrap()
            .lines()
            .filter(|l| l.contains("bundle create") && !l.contains('^') && !l.contains("--stdin"))
            .count()
    }
    fn cache(&self) -> PathBuf {
        self.path("main/.git/squeal/remote-bundles")
    }
    fn bundles(&self) -> Vec<PathBuf> {
        fs::read_dir(self.cache())
            .unwrap()
            .map(|f| f.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "bundle"))
            .collect()
    }
}
fn out(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("/usr/bin/git")
        .current_dir(dir)
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn another_commit_or_tag_does_not_pack_the_whole_history_again() {
    let r = Repo::new();
    r.copied("main", "m0");
    assert_eq!(r.full_packs(), 1);
    r.worktree("a");
    r.copied("a", "m1");
    // The same commit under a new tag has no object to send.
    r.git("main", &["tag", "light"]);
    r.copied("main", "m2");
    r.git("main", &["tag", "-am", "annotated", "heavy"]);
    r.copied("main", "m3");
    r.git("a", &["checkout", "-q", "--detach"]);
    r.copied("a", "m4");
    assert_eq!(r.full_packs(), 1);
}

#[test]
fn copies_at_once_share_one_whole_history() {
    let r = Repo::new();
    for name in ["a", "b", "c"] {
        r.worktree(name);
    }
    std::thread::scope(|s| {
        for name in ["a", "b", "c"] {
            let r = &r;
            s.spawn(move || r.copied(name, &format!("m-{name}")));
        }
    });
    assert_eq!(r.full_packs(), 1);
}

#[test]
fn a_copy_with_a_base_does_not_wait_for_one_that_packs() {
    let r = Repo::new();
    r.copied("main", "m0");
    r.worktree("a");
    let held = rusqlite::Connection::open(r.cache().join("bundle.lock.sqlite")).unwrap();
    held.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let start = std::time::Instant::now();
    r.copied("a", "m1");
    assert!(start.elapsed() < std::time::Duration::from_secs(10));
    assert_eq!(r.full_packs(), 1);
}

#[test]
fn rewritten_history_and_changed_tags_arrive_exactly() {
    let r = Repo::new();
    r.git("main", &["tag", "gone"]);
    r.commit("main", "two");
    r.git("main", &["tag", "moved"]);
    r.copied("main", "m0");
    // A name that becomes a directory cannot live beside the old one.
    r.git("main", &["tag", "-d", "gone"]);
    r.git("main", &["tag", "gone/deeper"]);
    r.git("main", &["commit", "-q", "--amend", "-m", "rewritten"]);
    r.git("main", &["tag", "-f", "moved"]);
    r.copied("main", "m1");
    assert_eq!(r.full_packs(), 1);
}

#[test]
fn nothing_there_tells_of_the_commit_that_was_sent_first() {
    let r = Repo::new();
    // An unpublished commit of one worktree, then the first copy of another one.
    r.worktree("sibling");
    r.git("sibling", &["tag", "-am", "x", "moved"]);
    r.git("sibling", &["tag", "gone"]);
    r.copied("sibling", "m0");
    r.commit("main", "release");
    r.git("main", &["tag", "-d", "gone"]);
    r.git("main", &["tag", "-fam", "y", "moved"]);
    for detach in [false, true] {
        if detach {
            r.git("main", &["checkout", "-q", "--detach"]);
        }
        let (two, one) = (format!("two-{detach}"), format!("one-{detach}"));
        r.copied("main", &two);
        assert_eq!(r.full_packs(), 1);
        // The same commit in one step, as it is without a base.
        let away = r.path("away");
        fs::rename(r.cache(), &away).unwrap();
        fs::write(r.path("git.log"), "").unwrap();
        r.copied("main", &one);
        assert_eq!(r.full_packs(), 1);
        fs::remove_dir_all(r.cache()).unwrap();
        fs::rename(&away, r.cache()).unwrap();
        assert_eq!(r.told(&two), r.told(&one));
        let sibling = r.git("sibling", &["rev-parse", "HEAD"]);
        assert!(!r.told(&two).contains(sibling.trim()));
    }
}

#[test]
fn a_copy_cut_after_the_first_step_leaves_no_commit_and_starts_again() {
    let r = Repo::new();
    r.copied("main", "m0");
    r.commit("main", "two");
    fs::write(r.path("cut"), "").unwrap();
    // The error ends the machine's acquire: no lane opens and no run starts.
    assert!(r.try_copy("main", "m1").is_err());
    let head = |args: &[&str]| {
        Command::new("/usr/bin/git")
            .current_dir(r.path("m1/root"))
            .args(args)
            .output()
            .unwrap()
    };
    assert!(!head(&["rev-parse", "--verify", "HEAD"]).status.success());
    assert_eq!(head(&["for-each-ref"]).stdout, b"");
    assert_eq!(head(&["ls-files"]).stdout, b"");
    fs::remove_file(r.path("cut")).unwrap();
    r.copied("main", "m1");
    r.copied("main", "m2");
    assert_eq!(r.told("m1"), r.told("m2"));
    assert_eq!(r.full_packs(), 1);
}

#[test]
fn a_copy_lost_in_the_middle_of_the_history_is_sent_again_from_its_start() {
    let r = Repo::new();
    r.commit_noise("main", "large", 4 << 20);
    r.copied("main", "m0");
    r.worktree("a");
    // The history of its own commit, then one that serves as a base.
    for (tree, machine) in [("main", "m1"), ("a", "m2")] {
        fs::write(r.path("half"), "").unwrap();
        assert!(r.try_copy(tree, machine).is_err());
        assert_eq!(fs::metadata(r.path("half")).unwrap().len(), 1_000_000);
        fs::remove_file(r.path("half")).unwrap();
        r.copied(tree, machine);
    }
    assert_eq!(r.full_packs(), 1);
}

#[test]
fn a_cut_first_step_changes_nothing_of_a_repository_that_was_there() {
    let r = Repo::new();
    r.copied("main", "m0");
    // A machine whose HEAD is not known here gets a first copy, too.
    let there = r.path("m1/root");
    fs::create_dir_all(&there).unwrap();
    r.git("m1/root", &["init", "-q", "-b", "other"]);
    r.commit("m1/root", "foreign");
    r.git(
        "m1/root",
        &["commit", "-q", "--amend", "-m", "foreign again"],
    );
    let before = r.told("m1");
    r.commit("main", "two");
    fs::write(r.path("cut"), "").unwrap();
    assert!(r.try_copy("main", "m1").is_err());
    let cut = r.told("m1");
    // Only the directory beside it is new. The next copy removes it.
    assert_eq!(cut.replace("\"git.first\", ", ""), before);
    fs::remove_file(r.path("cut")).unwrap();
    assert_eq!(
        r.copy("main", "m1").state(),
        local_git_state(&r.env("main"), None).unwrap().as_ref()
    );
    let after = r.told("m1");
    assert!(
        after.contains("foreign again") && !after.contains("git.first"),
        "{after}"
    );
}

#[test]
fn a_base_of_a_history_that_is_gone_here_is_not_sent() {
    let r = Repo::new();
    r.copied("main", "m0");
    r.git("main", &["checkout", "-q", "--orphan", "new"]);
    r.git("main", &["commit", "-qm", "unrelated"]);
    r.git("main", &["branch", "-D", "main"]);
    r.git("main", &["tag", "-d", "v1"]);
    r.git("main", &["reflog", "expire", "--expire=now", "--all"]);
    r.git("main", &["gc", "-q", "--prune=now"]);
    r.copied("main", "m1");
    assert_eq!(r.full_packs(), 2);
}

#[test]
fn a_damaged_base_falls_back_to_the_whole_history() {
    let r = Repo::new();
    // More than a pipe holds: the machine has read far into the base.
    r.commit_noise("main", "large", 1 << 20);
    r.copied("main", "m0");
    let [base] = &r.bundles()[..] else {
        panic!("one bundle")
    };
    // The refs still read well. Only the machine sees that the pack is cut.
    let bytes = fs::read(base).unwrap();
    fs::write(base, &bytes[..bytes.len() - 30]).unwrap();
    r.commit("main", "two");
    r.copied("main", "m1");
    assert_eq!(r.full_packs(), 2);
    r.commit("main", "three");
    r.copied("main", "m2");
    assert_eq!(r.full_packs(), 2);
}

#[test]
fn a_shallow_history_neither_takes_nor_leaves_a_base() {
    let r = Repo::new();
    for text in ["two", "three"] {
        r.commit("main", text);
    }
    r.copied("main", "m0");
    let url = format!("file://{}", r.path("main").display());
    out(
        r.dir.path(),
        &["clone", "-q", "--depth", "1", &url, "shallow"],
    );
    fs::create_dir_all(r.path("shallow/.git/squeal")).unwrap();
    // Even beside a base of the whole history.
    let cache = r.path("shallow/.git/squeal/remote-bundles");
    fs::rename(r.cache(), &cache).unwrap();
    r.commit("shallow", "four");
    r.copy("shallow", "m1");
    assert_eq!(r.full_packs(), 2);
    let there = |m: &str| r.git(&format!("{m}/root"), &["rev-parse", "HEAD"]);
    assert_eq!(there("m1"), r.git("shallow", &["rev-parse", "HEAD"]));
    fs::remove_dir_all(&cache).unwrap();
    r.copy("shallow", "m2");
    assert_eq!(r.full_packs(), 3);
    r.git("shallow", &["fetch", "-q", "--unshallow"]);
    r.commit("shallow", "five");
    r.copied("shallow", "m3");
    assert_eq!(r.full_packs(), 4);
}

#[test]
fn a_base_that_fell_far_behind_is_written_again() {
    let r = Repo::new();
    r.copied("main", "m0");
    // More than what a stale base may cost each copy.
    r.commit_noise("main", "large", 17 << 20);
    r.copied("main", "m1");
    assert_eq!(r.full_packs(), 2);
    r.commit("main", "after");
    r.copied("main", "m2");
    assert_eq!(r.full_packs(), 2);
}

/// 032-1295: the temporary folder is often in memory, as /run/user is. What this
/// thread writes is what it sends, and not a copy of the history there, too.
#[cfg(target_os = "linux")]
#[test]
fn a_first_copy_writes_no_second_history_to_another_filesystem() {
    use std::os::unix::fs::MetadataExt;
    let r = Repo::new();
    let temp = tempfile::tempdir_in("/dev/shm").unwrap();
    let device = |path: &Path| fs::metadata(path).unwrap().dev();
    if device(r.dir.path()) == device(temp.path()) {
        eprintln!("SKIPPED: /dev/shm and the temporary folder are one filesystem");
        return;
    }
    let size = 4 << 20;
    r.commit_noise("main", "large", size);
    r.worktree("a");
    let written = || {
        let io = fs::read_to_string("/proc/thread-self/io").unwrap();
        let line = io.lines().find_map(|l| l.strip_prefix("wchar: "));
        line.unwrap().parse::<usize>().unwrap()
    };
    // It packs, it finds the pack of its own commit, it finds a base.
    for (tree, machine) in [("main", "m0"), ("main", "m1"), ("a", "m2")] {
        let env = r.env_with(tree, temp.path());
        let before = written();
        let sent = ensure_git_tree(&env, &r.ssh, machine, BOOTSTRAP_DEADLINES, None).unwrap();
        let bytes = written() - before;
        assert_eq!(sent.state(), local_git_state(&env, None).unwrap().as_ref());
        assert!(
            (size..size + size / 4).contains(&bytes),
            "{machine}: {bytes} bytes for a history of {size}"
        );
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 0);
    }
    assert_eq!(r.full_packs(), 1);
}
