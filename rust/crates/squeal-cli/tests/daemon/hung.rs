//! 032-902: a daemon that hangs gives no greeting. The calls that can speak say
//! so once per session, and one that is only slow is never called hung.
use super::{Repo, deadline::daemon_pid, deadline::signal, seed};
use squeal_daemon::scratch::Scratch;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const HANGS: &str = "SQUEAL · Not validated: the daemon does not answer: its process ";
const AGAIN: &str = "SQUEAL · a daemon is validating again";

struct Killed(Child);
impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Continues the daemon even when an assertion fails while it is stopped.
struct Stopped(String);
impl Drop for Stopped {
    fn drop(&mut self) {
        signal(&self.0, "CONT");
    }
}

impl Repo {
    fn says(&self, session: &str, name: &str, event: &str) -> String {
        let out = self.hook_output("claude-code", session, name, event, &[]);
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    }
    fn batch(&self, session: &str) -> String {
        self.says(session, "post-tool-use", "PostToolUse")
    }
    fn socket(&self) -> PathBuf {
        let layout = Scratch::open_live_in(&self.root, Some(self.runtime.clone())).unwrap();
        layout.socket().unwrap()
    }
    /// A process in the daemon's place that listens and gives no greeting.
    fn mute(&self, then: &str) -> Killed {
        let socket = self.socket();
        let _ = fs::remove_file(&socket);
        let code = format!(
            "process.umask(0o177); require('net').createServer(() => {{}}).listen(process.argv[1], () => {{ {then} }})"
        );
        let node = std::env::var_os("SQUEAL_NODE").unwrap_or("node".into());
        let mut command = Command::new(node);
        command.args(["-e", &code]).arg(&socket);
        let child = Killed(command.stdin(Stdio::null()).spawn().unwrap());
        let by = Instant::now() + Duration::from_secs(20);
        while !fs::metadata(&socket).is_ok_and(|m| m.permissions().mode() & 0o777 == 0o600) {
            assert!(Instant::now() < by, "no listener");
            thread::sleep(Duration::from_millis(20));
        }
        // Its start still uses the CPU.
        thread::sleep(Duration::from_millis(500));
        child
    }
    fn seeded() -> Self {
        let repo = Self::new();
        seed(&repo.root, &repo.runtime);
        assert!(repo.cli().arg("start").output().unwrap().status.success());
        repo
    }
    /// A clone whose daemon has gone again.
    fn vacant() -> Self {
        let repo = Self::seeded();
        let pid = daemon_pid(&repo.root.join(".git"));
        repo.shutdown();
        let by = Instant::now() + Duration::from_secs(20);
        while fs::exists(format!("/proc/{pid}/task")).unwrap() {
            assert!(Instant::now() < by, "the daemon stays");
            thread::sleep(Duration::from_millis(20));
        }
        repo
    }
    /// As if the first ungreeted call was 20 s earlier.
    fn age_the_note(&self) {
        let folder = fs::read_dir(self.socket().parent().unwrap()).unwrap();
        let mut notes = folder
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "unheard"));
        let (path, None) = (notes.next().expect("a note"), notes.next()) else {
            panic!("one note per clone")
        };
        let mut bytes = fs::read(&path).unwrap();
        let since = i64::from_be_bytes(*bytes.first_chunk().unwrap()) - 20_000;
        bytes[..8].copy_from_slice(&since.to_be_bytes());
        fs::write(path, bytes).unwrap();
    }
}

#[test]
fn a_stopped_daemon_is_told_once_per_session_and_so_is_its_return() {
    let repo = Repo::seeded();
    for session in ["a", "b", "quiet", "deaf"] {
        let start = repo.says(session, "session-start", "SessionStart");
        assert!(start.contains("SQUEAL · registered"), "{start}");
    }
    let pid = daemon_pid(&repo.root.join(".git"));
    signal(&pid, "STOP");
    let stopped = Stopped(pid.clone());
    let line = format!("{HANGS}{pid} is stopped; no change has a result until it validates again.");
    // The first call already, and only one of those that run at once.
    let first = thread::scope(|s| {
        let calls = [0, 1, 2].map(|_| s.spawn(|| repo.batch("a")));
        calls.map(|c| c.join().unwrap())
    });
    let told = first.iter().filter(|text| text.contains(&line)).count();
    assert_eq!(told, 1, "{first:?}");
    assert_eq!(first.iter().filter(|text| text.is_empty()).count(), 2);
    assert_eq!(repo.batch("a"), "");
    // An event that cannot say it does not use it up.
    assert_eq!(repo.says("b", "stop", "Stop"), "");
    // Nor do a call and a start whose output nobody reads.
    let unheard = |s, name, event| repo.hook_unheard("claude-code", s, name, event, &[]);
    unheard("b", "post-tool-use", "PostToolUse");
    unheard("deaf", "post-tool-use", "PostToolUse");
    unheard("new", "session-start", "SessionStart");
    assert!(repo.batch("b").contains(&line));
    let new = repo.says("new", "session-start", "SessionStart");
    assert!(new.contains(&line) && !new.contains("not running"), "{new}");
    drop(stopped);

    let back = repo.batch("a");
    assert_eq!(back.matches(AGAIN).count(), 1, "{back}");
    assert!(!repo.batch("a").contains(AGAIN));
    assert!(!repo.batch("quiet").contains(AGAIN));
    // Nor one that could not print that it hangs.
    assert!(!repo.batch("deaf").contains(AGAIN));

    // Another hang of the same daemon is told again.
    signal(&pid, "STOP");
    let _stopped = Stopped(pid);
    assert!(repo.batch("a").contains(&line));
}

#[test]
fn a_daemon_without_any_work_is_told_with_a_later_call_only() {
    let repo = Repo::vacant();
    // Blocks its only thread for good, as a deadlock does.
    let _mute = repo.mute("Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0)");
    assert_eq!(repo.batch("a"), "");
    assert_eq!(repo.batch("a"), "");
    repo.age_the_note();
    let told = repo.batch("a");
    assert!(
        told.contains(HANGS) && told.contains(" has done nothing for "),
        "{told}"
    );
    assert_eq!(repo.batch("a"), "");
    // The next session does not wait for it anew.
    assert!(repo.batch("b").contains(HANGS));
}

#[test]
fn a_daemon_that_works_without_a_greeting_is_never_called_hung() {
    let repo = Repo::vacant();
    // It accepts every call, so it uses the CPU between two of them.
    let _mute = repo.mute("");
    for _ in 0..2 {
        assert_eq!(repo.batch("a"), "");
        repo.age_the_note();
    }
    assert_eq!(repo.batch("a"), "");
}

/// Another process in its place is another daemon, whatever the note says.
#[test]
fn the_note_of_a_daemon_that_was_replaced_says_nothing_of_the_next() {
    let repo = Repo::vacant();
    let block = "Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0)";
    let first = repo.mute(block);
    assert_eq!(repo.batch("a"), "");
    repo.age_the_note();
    drop(first);
    let _next = repo.mute(block);
    assert_eq!(repo.batch("a"), "");
}
