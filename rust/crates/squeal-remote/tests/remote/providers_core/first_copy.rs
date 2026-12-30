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
        let home = self.dir.path();
        WorktreeEnv::new(
            self.path(tree),
            home.into(),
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
    fn worktree(&self, name: &str) {
        let path = self.path(name);
        self.git(
            "main",
            &["worktree", "add", "-qb", name, path.to_str().unwrap()],
        );
        self.commit(name, name);
    }
    fn copy(&self, tree: &str, machine: &str) -> GitTree {
        let deadlines = BootstrapDeadlines {
            bundle_ms: 20_000,
            ..BOOTSTRAP_DEADLINES
        };
        ensure_git_tree(&self.env(tree), &self.ssh, machine, deadlines, None).unwrap()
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
    // Not compressible, and more than what a stale base may cost each copy.
    let mut x = 1u64;
    let noise = (0..17 * 1024 * 128)
        .flat_map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x.to_le_bytes()
        })
        .collect::<Vec<_>>();
    fs::write(r.path("main/noise"), noise).unwrap();
    r.commit("main", "large");
    r.copied("main", "m1");
    assert_eq!(r.full_packs(), 2);
    r.commit("main", "after");
    r.copied("main", "m2");
    assert_eq!(r.full_packs(), 2);
}
