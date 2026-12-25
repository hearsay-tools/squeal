//! 032-593: sessions that start at the same moment in one worktree. Each registration moves the
//! mark that the others had read, and all but the first were refused: no line from Squeal at all.
use super::{Repo, seed};
use std::{
    process::{Command, Output},
    thread,
    time::{Duration, Instant},
};

impl Repo {
    fn serving() -> Self {
        let repo = Self::new();
        seed(&repo.root, &repo.runtime);
        let setup = repo.cli().arg("start").output().unwrap();
        assert!(setup.status.success(), "{setup:?}");
        repo
    }

    /// The event in `n` sessions of this worktree at the same moment.
    pub(super) fn together(&self, n: usize, name: &str, event: &str) -> Vec<Output> {
        thread::scope(|s| {
            let calls = (0..n).map(|i| s.spawn(move || self.one_of(n, i, name, event)));
            let calls: Vec<_> = calls.collect();
            calls.into_iter().map(|c| c.join().unwrap()).collect()
        })
    }

    fn one_of(&self, n: usize, i: usize, name: &str, event: &str) -> Output {
        let harness = ["claude-code", "codex"][i % 2];
        self.hook_output(harness, &format!("{n}-{i}"), name, event, &[])
    }

    /// `n` sessions start and each is registered and told so: at once, or by its next hook when a
    /// slow machine left its start no time. Returns how many were told at once.
    pub(super) fn start_together(&self, n: usize) -> usize {
        let starts = self.together(n, "session-start", "SessionStart");
        let told = starts.iter().filter(|out| !out.stdout.is_empty()).count();
        for (i, mut out) in starts.into_iter().enumerate() {
            if out.stdout.is_empty() {
                out = self.one_of(n, i, "user-prompt-submit", "UserPromptSubmit");
            }
            tells(&out, "SQUEAL · registered");
        }
        let db = rusqlite::Connection::open(self.root.join(".git/squeal/store.sqlite")).unwrap();
        let sql = "SELECT count(*) FROM consumers WHERE session_id LIKE ?||'-%'";
        let count: i64 = db.query_row(sql, [n as i64], |row| row.get(0)).unwrap();
        assert_eq!(count, n as i64);
        told
    }
}

pub(super) fn tells(out: &Output, text: &str) {
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stdout).contains(text),
        "no {text:?}: {out:?}"
    );
}

#[test]
fn sessions_that_start_at_the_same_moment_are_all_registered_and_told() {
    let repo = Repo::serving();
    let told: usize = [2, 4, 8].map(|n| repo.start_together(n)).iter().sum();
    println!("told at once: {told} of 14");
    // Normally all of them. It was one or two of each group.
    assert!(told > 7, "{told} of 14");
}

/// Whatever a new session's hook holds at that moment, a tool hook of an older one answers inside
/// its own limit of 1.8 s.
#[test]
fn a_start_that_is_stopped_or_killed_does_not_hold_an_older_session() {
    let repo = Repo::serving();
    let started = repo.hook_output("claude-code", "old", "session-start", "SessionStart", &[]);
    tells(&started, "SQUEAL · registered");
    for ms in (0..60).step_by(4) {
        let session = format!("new-{ms}");
        let mut new = repo.hook_child("codex", &session, "session-start", "SessionStart", &[]);
        thread::sleep(Duration::from_millis(ms));
        let signal = ["-STOP", "-KILL"][ms as usize / 4 % 2];
        let pid = new.id().to_string();
        let sent = Command::new("kill").args([signal, &pid]).status();
        assert!(sent.unwrap().success());
        let began = Instant::now();
        let tool = repo.hook_output(
            "claude-code",
            "old",
            "post-tool-batch",
            "PostToolBatch",
            &[],
        );
        let took = began.elapsed();
        new.kill().unwrap();
        new.wait().unwrap();
        tells(&tool, "");
        assert!(took < Duration::from_millis(1800), "{ms} ms: {took:?}");
    }
}
