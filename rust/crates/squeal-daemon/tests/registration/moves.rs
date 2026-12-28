//! 032-742: the hook after a tool call waits for the report of a commit. A
//! switch has no commit, and its listing can take longer than a hook has.
use super::*;
use crate::common::git;
use rusqlite::OptionalExtension;
use squeal_json::Value;
use std::{os::unix::fs::PermissionsExt, path::PathBuf};

/// Less than the wait, which is 0.5 s, and far more than a look at the reflog.
const NO_WAIT: Duration = Duration::from_millis(250);

/// A hook that waited so long waited its whole 0.5 s.
const WHOLE_WAIT: Duration = Duration::from_millis(450);
const TRIES: usize = 5;

fn reports(repo: &Repo) -> Option<Value> {
    let key = "SELECT value FROM meta WHERE key LIKE 'commit-reports:%'";
    let row = repo.read(|tx| tx.query_row(key, [], |r| r.get::<_, String>(0)).optional());
    row.map(|row| squeal_json::parse(&row).unwrap())
}

struct Bed {
    repo: Repo,
    owner: Handle,
    _pool: Owners,
}
impl Bed {
    /// On `main`. `one` and `two` have other files.
    fn new() -> Self {
        let repo = Repo::live(fixture::journal::PASS, false);
        let root = &repo.root;
        git(root, &["branch", "-M", "main"]);
        for name in ["one", "two"] {
            git(root, &["checkout", "-qb", name, "main"]);
            fs::write(root.join("n.mjs"), format!("export default '{name}';")).unwrap();
            git(root, &["add", "n.mjs"]);
            git(root, &["commit", "-qm", name]);
        }
        git(root, &["checkout", "-q", "main"]);
        let mut set = settings(root);
        set.git = root.parent().unwrap().join("git");
        // The engine cannot list while the file `hold` is there.
        let slow = "#!/bin/sh\nn=0\nwhile [ -e ../hold ] && [ $n -lt 400 ]; do /bin/sleep .02; n=$((n+1)); done\nexec /usr/bin/git \"$@\"\n";
        fs::write(&set.git, slow).unwrap();
        fs::set_permissions(&set.git, fs::Permissions::from_mode(0o700)).unwrap();
        let pool = owners(&repo);
        let owner = pool.start(set).unwrap();
        owner.refresh(false, end()).unwrap();
        Self {
            repo,
            owner,
            _pool: pool,
        }
    }
    fn git(&self, args: &[&str]) {
        git(&self.repo.root, args);
    }
    fn hold(&self) -> PathBuf {
        self.repo.root.parent().unwrap().join("hold")
    }
    /// How long the hook of the tool call waited.
    fn hook(&self) -> Duration {
        let began = Instant::now();
        self.owner.sync_on_head_move(end());
        began.elapsed()
    }
    /// What `step` commits is reported with its own hook. That one waits at most
    /// 0.5 s, and a slow machine can need more: then `step` is done again.
    fn with_the_call(&self, what: &str, step: impl Fn(usize)) {
        for n in 1..=TRIES {
            step(n);
            let took = self.hook();
            if self.reported() {
                return;
            }
            eprintln!("{what}: try {n} of {TRIES}, no report after {took:?}");
            assert!(took >= WHOLE_WAIT, "{what}: the hook did not wait");
            // It comes with a later hook. The next try begins after it.
            wait(|| {
                self.hook();
                self.reported()
            });
        }
        panic!("{what}: no report with the call in {TRIES} tries");
    }
    /// The report of the present commit is stored now, not later.
    fn reported(&self) -> bool {
        let head = squeal_presence::read_git_head(&self.repo.root).unwrap();
        reports(&self.repo).is_some_and(|row| row["seen"].as_str() == head.as_deref())
    }
    fn stored(&self) -> usize {
        reports(&self.repo).map_or(0, |row| row["reports"].as_array().unwrap().len())
    }
    fn ends(self) {
        self.owner.retire(end()).unwrap();
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_switch_does_not_hold_the_hook_for_a_slow_listing() {
    let bed = Bed::new();
    fs::write(bed.hold(), "").unwrap();
    bed.git(&["checkout", "-q", "one"]);
    let took = bed.hook();
    assert!(took < NO_WAIT, "{took:?}");
    // Again before the listing: nor does the next call wait.
    bed.git(&["checkout", "-q", "two"]);
    let took = bed.hook();
    assert!(took < NO_WAIT, "{took:?}");
    assert!(!bed.reported());
    fs::remove_file(bed.hold()).unwrap();
    // Nobody asks again. The last commit has its report, and only that one.
    wait(|| bed.reported());
    assert_eq!(bed.stored(), 1);
    bed.ends();
}

/// No watched file changes, so nothing but the hook tells the engine.
#[test]
#[ignore = "requires paired Node executables"]
fn a_reset_that_changes_no_file_is_reported_without_a_wait() {
    let bed = Bed::new();
    bed.git(&["commit", "-q", "--allow-empty", "-m", "x"]);
    bed.hook();
    // Only the start: on a slow machine the hook ends before the report.
    wait(|| bed.reported());
    fs::write(bed.hold(), "").unwrap();
    bed.git(&["reset", "-q", "--soft", "HEAD~1"]);
    let took = bed.hook();
    assert!(took < NO_WAIT, "{took:?}");
    fs::remove_file(bed.hold()).unwrap();
    let asked = Instant::now();
    wait(|| bed.reported());
    assert!(asked.elapsed() < Duration::from_secs(3));
    bed.ends();
}

#[test]
#[ignore = "requires paired Node executables"]
fn the_report_of_a_commit_comes_with_the_same_call() {
    let bed = Bed::new();
    let commit = || bed.git(&["commit", "-q", "--allow-empty", "-m", "nothing"]);
    bed.with_the_call("a commit alone", |_| commit());
    bed.with_the_call("with an edit of the same call", |n| {
        fs::write(bed.repo.root.join("n.mjs"), format!("export default {n};")).unwrap();
        bed.git(&["add", "n.mjs"]);
        bed.git(&["commit", "-qm", "an edit"]);
    });
    bed.with_the_call("after a switch in the same call", |n| {
        if n > 1 {
            bed.git(&["checkout", "-q", "main"]);
        }
        bed.git(&["checkout", "-q", "one"]);
        commit();
    });
    bed.with_the_call("before a switch in the same call", |n| {
        if n > 1 {
            bed.git(&["checkout", "-q", "one"]);
        }
        commit();
        bed.git(&["checkout", "-q", "two"]);
    });
    bed.ends();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_move_that_the_reflog_does_not_explain_waits() {
    let bed = Bed::new();
    fs::write(bed.hold(), "").unwrap();
    bed.git(&["-c", "core.logAllRefUpdates=false", "checkout", "-q", "one"]);
    fs::remove_file(bed.repo.root.join(".git/logs/HEAD")).unwrap();
    let took = bed.hook();
    assert!(took >= WHOLE_WAIT, "{took:?}");
    fs::remove_file(bed.hold()).unwrap();
    wait(|| bed.reported());
    bed.ends();
}
