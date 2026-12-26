//! Claude Code's 2 s PostToolBatch budget counts from spawn to exit, as the
//! benchmark gate measures it (beta.5 R5, repair 2). A stopped daemon blocks
//! the real hook until just before its watchdog; the owed failure stays owed for the next.
use super::{Repo, seed};
use std::{
    ffi::OsStr,
    fs,
    os::unix::ffi::OsStrExt,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

/// The real daemon serving this clone (`--serve-live-inherited <common dir>`).
pub(super) fn daemon_pid(common: &Path) -> String {
    let by = Instant::now() + Duration::from_secs(8);
    loop {
        for entry in fs::read_dir("/proc").unwrap().flatten() {
            let name = entry.file_name();
            if !name.to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let Ok(cmdline) = fs::read(entry.path().join("cmdline")) else {
                continue;
            };
            let args = cmdline.split(|b| *b == 0).collect::<Vec<_>>();
            if args.contains(&&b"--serve-live-inherited"[..])
                && args
                    .iter()
                    .any(|a| Path::new(OsStr::from_bytes(a)) == common)
            {
                return name.to_string_lossy().into_owned();
            }
        }
        assert!(Instant::now() < by, "no daemon for {common:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub(super) fn signal(pid: &str, name: &str) {
    let ok = Command::new("kill")
        .args([&format!("-{name}"), pid])
        .status()
        .unwrap()
        .success();
    assert!(ok, "kill -{name} {pid}");
}

/// Continues the daemon even when an assertion fails while it is stopped.
struct Stopped(String);
impl Stopped {
    fn new(pid: String) -> Self {
        signal(&pid, "STOP");
        Self(pid)
    }
}
impl Drop for Stopped {
    fn drop(&mut self) {
        signal(&self.0, "CONT");
    }
}

impl Repo {
    fn timed_batch(&self) -> (Duration, std::process::Output) {
        let began = Instant::now();
        let output = self.hook_output(
            "claude-code",
            "claude-code",
            "post-tool-use",
            "PostToolUse",
            &[],
        );
        (began.elapsed(), output)
    }
}

#[test]
fn blocked_post_tool_batch_exits_inside_the_host_budget_and_keeps_owed_news() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    // A started daemon watches the edit; a hook-only one waits for a tool edit.
    let setup = repo.cli().arg("start").output().unwrap();
    assert!(setup.status.success(), "{setup:?}");
    let start = repo.hook("claude-code", "session-start", "SessionStart");
    assert!(start.contains("SQUEAL · registered"), "{start}");
    fs::write(
        repo.root.join("x.test.mjs"),
        "import test from 'node:test'; test('edit',()=>{throw Error('intentional')});",
    )
    .unwrap();
    let db = rusqlite::Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap();
    let until = Instant::now() + Duration::from_secs(30);
    while !db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM results WHERE outcome='fail' AND revision>0)",
            [],
            |row| row.get::<_, bool>(0),
        )
        .unwrap()
    {
        assert!(Instant::now() < until, "no automatic failure");
        std::thread::sleep(Duration::from_millis(50));
    }

    let pid = daemon_pid(&repo.root.join(".git"));
    let (took, blocked) = {
        let _stopped = Stopped::new(pid);
        repo.timed_batch()
    };
    // Blocked for as long as a call can wait, not an early success. It says why
    // (032-902).
    assert!(blocked.status.success(), "{blocked:?}");
    let text = String::from_utf8_lossy(&blocked.stdout);
    assert!(
        text.contains(" is stopped; no change has a result"),
        "{text}"
    );
    assert!(took >= Duration::from_millis(1500), "{took:?}: {blocked:?}");
    assert!(took < Duration::from_secs(2), "{took:?}: {blocked:?}");

    // Normal delivery: the blocked hook voted nothing, so the failure is owed.
    let (took, next) = repo.timed_batch();
    assert!(next.status.success(), "{next:?}");
    let text = String::from_utf8(next.stdout).unwrap();
    assert!(
        text.contains("FAIL") && text.contains("intentional"),
        "{took:?}: {text}"
    );
    assert!(took < Duration::from_secs(2), "{took:?}");
}
