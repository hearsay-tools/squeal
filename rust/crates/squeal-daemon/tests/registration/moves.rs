//! 032-742: the hook after a tool call waits for the report of a commit. A
//! switch has no commit, and its listing can take longer than a hook has.
use super::*;
use crate::common::git;
use rusqlite::OptionalExtension;
use squeal_json::Value;
use std::{os::unix::fs::PermissionsExt, path::PathBuf};

#[path = "moves/left.rs"]
mod left;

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

const OTHER: &str = "import {it} from 'vitest';it('works',()=>{});";

/// With Vitest, and with these files beside the policy.
pub(super) fn vitest(files: &[(&str, &str)]) -> Repo {
    Repo::init(|root| {
        fs::write(root.join("package.json"), r#"{"type":"module"}"#).unwrap();
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        std::os::unix::fs::symlink(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
            root.join("node_modules/vitest"),
        )
        .unwrap();
        let policy = r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"lint":{"enabled":false}}"#;
        fs::write(root.join("squeal.config.json"), policy).unwrap();
        for (name, text) in files {
            fs::write(root.join(name), text).unwrap();
        }
    })
}

/// 032-1021: another branch at the same commit changes no file and no commit.
/// The hook alone tells the engine, and only a test that read `HEAD` runs.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn another_branch_at_the_same_commit_runs_what_read_the_branch() {
    let looks = "import {it} from 'vitest';import fs from 'node:fs';\
        it('works',()=>{fs.existsSync('.git');fs.readFileSync('.git/HEAD','utf8')});";
    let repo = vitest(&[("looks.test.mjs", looks), ("other.test.mjs", OTHER)]);
    let saved = |file: &str| -> i64 {
        let sql = "SELECT count(DISTINCT r.key) FROM results r JOIN checks c ON c.id=r.check_id
            WHERE c.test_path=?1 AND c.kind='test' AND r.outcome='pass'";
        repo.read(|tx| tx.query_row(sql, [file], |r| r.get(0)))
    };
    let pool = owners(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    let rests = || h.last().is_ok_and(|o| o.ready && !o.running);
    wait(|| rests() && saved("looks.test.mjs") == 1 && saved("other.test.mjs") == 1);
    git(
        &repo.root,
        &["commit", "-q", "--allow-empty", "-m", "same branch"],
    );
    h.sync_on_head_move(end());
    git(&repo.root, &["checkout", "-qb", "another"]);
    h.sync_on_head_move(end());
    wait(|| rests() && saved("looks.test.mjs") == 2);
    assert_eq!(saved("other.test.mjs"), 1);
    // Back again: the first pass holds, and nothing runs.
    let runs =
        || -> i64 { repo.read(|tx| tx.query_row("SELECT count(*) FROM runs", [], |r| r.get(0))) };
    let before = runs();
    git(&repo.root, &["checkout", "-q", "-"]);
    h.sync_on_head_move(end());
    std::thread::sleep(Duration::from_secs(1));
    wait(rests);
    assert_eq!((runs(), saved("looks.test.mjs")), (before, 2));
    assert!(!h.retire(end()).unwrap().failed);
}

/// 032-1264: a status of a worktree at rest compares the files and opens no
/// host. No file tells it that a test read another branch or other settings.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_status_at_rest_tells_no_pass_of_another_branch() {
    let moves: [(&str, &[&str]); 2] = [
        ("HEAD", &["checkout", "-qb", "another"]),
        ("config", &["config", "test.mode", "red"]),
    ];
    for (name, change) in moves {
        let looks = format!(
            "import {{it}} from 'vitest';import fs from 'node:fs';\
             it('works',()=>{{fs.existsSync('.git');fs.readFileSync('.git/{name}','utf8')}});"
        );
        let repo = vitest(&[("looks.test.mjs", &looks)]);
        let pool = owners(&repo);
        let h = pool.start(settings(&repo.root)).unwrap();
        wait(|| h.refresh(false, end()).is_ok_and(|s| s.observation.ready));
        wait(|| h.last().is_ok_and(|o| o.quiet && !o.running));
        let rest = || h.rest(end()).ok().and_then(|s| s.observation.rest);
        let query = crate::socket::Checkpoint {
            files: ["looks.test.mjs".to_owned()].into(),
            selection: true,
            rest: rest(),
            ..Default::default()
        };
        let answer = h.checkpoint(query, end()).unwrap();
        // Elsewhere a status lists first: only Linux says which program a host runs.
        if cfg!(target_os = "linux") {
            assert_eq!(answer["result"], "pass");
            assert!(h.last().unwrap().quiet, "it opened the hosts");
        }
        git(&repo.root, change);
        assert_eq!(rest(), None, "{name}");
        assert!(!h.retire(end()).unwrap().failed);
    }
}

/// 032-872: neither test asks for `.git` itself. Its pass is of the branch and of the
/// settings that it read, also when a file that it imports is as it was before.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_test_that_reads_only_a_name_below_git_keeps_no_old_pass() {
    let reads = |name: &str, bad: &str| {
        format!(
            "import {{it}} from 'vitest';import fs from 'node:fs';import './both.mjs';\
             it('works',()=>{{if(fs.readFileSync('.git/{name}','utf8').includes('{bad}'))throw Error('{bad}')}});"
        )
    };
    let (branch, setting) = (reads("HEAD", "another"), reads("config", "red"));
    let repo = vitest(&[
        ("both.mjs", "export default 0;"),
        ("branch.test.mjs", &branch),
        ("setting.test.mjs", &setting),
        ("other.test.mjs", OTHER),
    ]);
    let root = &repo.root;
    git(root, &["config", "test.mode", "blue"]);
    // The key now, and what is known at it.
    let now = |file: &str| -> Option<(String, String)> {
        let sql = "SELECT k.key,s.outcome FROM test_file_keys k
            JOIN checks c ON c.project=k.project AND c.test_path=k.path AND c.kind='test'
            JOIN known_states s ON s.check_id=c.id AND s.worktree_id=k.worktree_id
            WHERE k.path=?1 AND s.validity='current'";
        repo.read(|tx| {
            tx.query_row(sql, [file], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()
        })
    };
    let pool = owners(&repo);
    let h = pool.start(settings(root)).unwrap();
    let reaches = |file: &str, outcome: &str, not: &str| -> String {
        let mut key = String::new();
        wait(|| {
            let rests = h.last().is_ok_and(|o| o.ready && !o.running);
            let Some((at, said)) = now(file).filter(|_| rests) else {
                return false;
            };
            key = at;
            key != not && said == outcome
        });
        key
    };
    let files = ["branch.test.mjs", "setting.test.mjs", "other.test.mjs"];
    let [one, blue, other] = files.map(|file| reaches(file, "pass", ""));

    git(root, &["checkout", "-qb", "another"]);
    h.sync_on_head_move(end());
    let another = reaches(files[0], "fail", &one);
    git(root, &["config", "test.mode", "red"]);
    h.sync_on_head_move(end());
    let red = reaches(files[1], "fail", &blue);
    // Neither was news for who reads none of it.
    assert_eq!(reaches(files[2], "pass", ""), other);

    // The shared import changes, and is as before again: the passes of before
    // are of another branch and of other settings.
    for (text, back) in [("export default 1;", false), ("export default 0;", true)] {
        fs::write(root.join("both.mjs"), text).unwrap();
        h.refresh(false, end()).unwrap();
        for (file, last) in [(files[0], &another), (files[1], &red)] {
            let key = reaches(file, "fail", if back { "" } else { last });
            assert!(!back || key == *last, "{file}");
        }
    }
    git(root, &["checkout", "-q", "-"]);
    git(root, &["config", "test.mode", "blue"]);
    h.sync_on_head_move(end());
    assert_eq!(reaches(files[0], "pass", &another), one);
    assert_eq!(reaches(files[1], "pass", &red), blue);
    assert!(!h.retire(end()).unwrap().failed);
}
