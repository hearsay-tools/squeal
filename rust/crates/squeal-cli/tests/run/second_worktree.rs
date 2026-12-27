//! 032-1024. Two worktrees are open, and neither lists again: a request in one
//! still takes what the other has passed meanwhile, as the TypeScript CLI does.
use super::{Repo, repairs::until};
use std::{
    fs,
    path::{Path, PathBuf},
};

const TESTS: usize = 3;

struct Two {
    r: Repo,
    b: PathBuf,
}
impl Two {
    fn new(vitest: bool) -> Self {
        let r = Repo::new();
        if vitest {
            r.only_vitest("globals:false", "");
        } else {
            fs::remove_file(r.root.join("x.test.mjs")).unwrap();
            r.put(".gitignore", "node_modules/\n");
        }
        for n in 1..=TESTS {
            let test = if vitest {
                format!(
                    "import {{test}} from 'vitest';import {{v}} from './m{n}.mjs';test('t',()=>{{if(!v)throw Error('red')}});"
                )
            } else {
                format!(
                    "import test from 'node:test';import {{v}} from './m{n}.mjs';test('t',()=>{{if(!v)throw Error('red')}});"
                )
            };
            r.put(&format!("t{n}.test.mjs"), &test);
            r.put(&format!("m{n}.mjs"), "export const v=1;");
        }
        let two = Self {
            b: r.root.with_file_name("b"),
            r,
        };
        let user = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
        two.git(&["add", "-A"]);
        two.git(&[&user[..], &["commit", "-qm", "tests"]].concat());
        two.git(&["worktree", "add", "-q", "--detach", "../b"]);
        let modules = two.b.join("node_modules");
        fs::create_dir_all(&modules).unwrap();
        if vitest {
            for name in ["vitest", "@vitest"] {
                let real = fs::canonicalize(two.r.root.join("node_modules").join(name)).unwrap();
                std::os::unix::fs::symlink(real, modules.join(name)).unwrap();
            }
        }
        two
    }
    fn git(&self, args: &[&str]) {
        assert!(self.r.cmd("git").args(args).status().unwrap().success());
    }
    fn cli(&self, at: &Path, args: &[&str]) -> (Option<i32>, String) {
        let mut cmd = self.r.cmd(env!("CARGO_BIN_EXE_squeal"));
        let out = cmd.current_dir(at).args(args).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
        (out.status.code(), text.into_owned())
    }
    /// Both have listed their tests, and no test has run.
    fn listed(self) -> Self {
        for at in [&self.r.root, &self.b] {
            assert_eq!(self.cli(at, &["start"]).0, Some(0));
            until(|| {
                let (_, text) = self.cli(at, &["status", "--wait", "1000"]);
                text.contains(&format!("{TESTS} unknown"))
            });
        }
        assert_eq!((self.ran(&self.r.root), self.ran(&self.b)), (0, 0));
        self
    }
    /// How many test files the worktree has run.
    fn ran(&self, at: &Path) -> i64 {
        let root = at.canonicalize().unwrap();
        let id = squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
        let sql =
            "SELECT coalesce(sum(json_array_length(test_files)),0) FROM runs WHERE worktree_id=?";
        self.r.db().query_row(sql, [id], |row| row.get(0)).unwrap()
    }
    #[track_caller]
    fn run(&self, at: &Path, args: &[&str], code: i32, ran: i64) -> String {
        let before = self.ran(at);
        let args = [&["run"], args, &["--wait", "30000"]].concat();
        let (exit, text) = self.cli(at, &args);
        assert_eq!(exit, Some(code), "{args:?}: {text}");
        assert_eq!(self.ran(at) - before, ran, "{args:?}: {text}");
        if args[1].starts_with("--") {
            let now = format!("{} already current, {ran} run now", TESTS as i64 - ran);
            assert!(text.contains(&now), "{text}");
        }
        text
    }
    fn first_passes(&self) {
        self.run(&self.r.root, &["--all"], 0, TESTS as i64);
    }
}

#[test]
fn a_request_takes_what_another_open_worktree_has_passed() {
    let two = Two::new(false).listed();
    two.first_passes();
    let text = two.run(&two.b, &["tests", "t1.test.mjs"], 0, 0);
    assert!(text.contains("0 queued by this request"), "{text}");
    two.run(&two.b, &["--fast"], 0, 0);
    two.run(&two.b, &["--all"], 0, 0);
    // Asked for by force it runs here.
    two.run(&two.b, &["--all", "--force"], 0, TESTS as i64);
}

#[test]
fn a_group_takes_what_another_open_worktree_has_passed() {
    let two = Two::new(false).listed();
    two.first_passes();
    two.run(&two.b, &["tests"], 0, 0);
}

#[test]
#[ignore = "requires pnpm install"]
fn vitest_takes_what_another_open_worktree_has_passed() {
    let two = Two::new(true).listed();
    two.first_passes();
    two.run(&two.b, &["--all"], 0, 0);
}

#[test]
fn a_forced_request_and_a_retry_take_nothing() {
    let two = Two::new(false).listed();
    two.first_passes();
    two.run(&two.b, &["--all", "--force"], 0, TESTS as i64);
    let two = Two::new(false).listed();
    two.first_passes();
    let (code, text) = two.cli(&two.b, &["retry", "t1.test.mjs", "--reason", "environment"]);
    assert_eq!(code, Some(0), "{text}");
    until(|| two.ran(&two.b) == 1);
}

/// The verdict is of the files that this worktree has on disk.
#[test]
fn a_file_that_differs_here_runs_here() {
    let two = Two::new(false).listed();
    two.first_passes();
    fs::write(two.b.join("m1.mjs"), "export const v=2;").unwrap();
    two.run(&two.b, &["--all"], 0, 1);
    fs::write(two.b.join("m2.mjs"), "export const v=0;").unwrap();
    two.run(&two.b, &["--all"], 1, 1);
}

/// The human ruled on 2026-10-09 (001-170).
#[test]
fn another_worktrees_failure_runs_here() {
    let two = Two::new(false);
    for at in [&two.r.root, &two.b] {
        fs::write(at.join("m1.mjs"), "export const v=0;").unwrap();
    }
    let two = two.listed();
    let (code, text) = two.cli(&two.r.root, &["run", "--all", "--wait", "30000"]);
    assert_eq!(code, Some(1), "{text}");
    let before = two.ran(&two.b);
    let (code, text) = two.cli(&two.b, &["run", "--all", "--wait", "30000"]);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("2 already current, 1 run now"), "{text}");
    // A new failure may be looked at once more. The passes are not run.
    assert!((1..=2).contains(&(two.ran(&two.b) - before)), "{text}");
}

/// The first one goes on to a state that fails. Its pass of the files as they
/// are here stays proven, and its failure is of other files.
#[test]
fn a_pass_counts_after_the_other_worktree_has_moved_on() {
    let two = Two::new(false).listed();
    two.first_passes();
    fs::write(two.r.root.join("m1.mjs"), "export const v=0;").unwrap();
    let (code, text) = two.cli(&two.r.root, &["run", "--all", "--wait", "30000"]);
    assert_eq!(code, Some(1), "{text}");
    two.run(&two.b, &["--all"], 0, 0);
}

/// Both at once: each file is run or taken over, and the verdict stands.
#[test]
fn the_other_worktree_changes_while_this_one_asks() {
    let two = Two::new(false).listed();
    two.first_passes();
    std::thread::scope(|s| {
        s.spawn(|| {
            for v in [0, 2, 0] {
                fs::write(two.r.root.join("m1.mjs"), format!("export const v={v};")).unwrap();
                two.cli(&two.r.root, &["run", "--all", "--wait", "30000"]);
            }
        });
        let (code, text) = two.cli(&two.b, &["run", "--all", "--wait", "30000"]);
        assert_eq!(code, Some(0), "{text}");
    });
    let (code, text) = two.cli(&two.b, &["run", "--all", "--wait", "30000"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("3 already current, 0 run now"), "{text}");
}
