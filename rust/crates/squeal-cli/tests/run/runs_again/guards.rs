//! 032-1057: what the hooks must not take from a row that stays current while
//! its file runs again: a pass, an old mark, or the run of another worktree.
use super::*;

/// `x` is required when a turn ends.
const REQUIRED: &str = r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],
    "checks":[{"name":"last","runner":"nodeTest","tests":["x.test.mjs"],"at":"stop"}],
    "baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#;
/// Each known failure holds a turn.
const BLOCKING: &str = r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],
    "stop":{"blockOnKnownFailures":true},
    "baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#;
const HELD: &str = r#""decision":"block""#;

impl Bed {
    /// The key that the store has for the file of this worktree.
    fn key(&self, name: &str) -> Option<String> {
        let sql = "SELECT key FROM test_file_keys WHERE path=? AND worktree_id=?";
        let args = [format!("{name}.test.mjs"), self.id()];
        self.0.db().query_row(sql, args, |r| r.get(0)).unwrap()
    }

    /// `x` gets this text, whose first run is held, and its new key is known.
    #[track_caller]
    fn edits_x(&self, body: &str) {
        let old = self.key("x");
        self.hold("x", 1);
        self.write("x", body);
        until(|| {
            let key = self.key("x");
            key.is_some() && key != old
        });
    }

    fn id(&self) -> String {
        let root = self.0.root.canonicalize().unwrap();
        squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap())
    }

    /// Files with a pending mark, in all worktrees or only in this one.
    fn marks(&self, only: bool) -> i64 {
        let sql = "SELECT count(*) FROM test_file_keys
            WHERE pending IS NOT NULL AND (?1='' OR worktree_id=?1)";
        let id = if only { self.id() } else { String::new() };
        self.0.db().query_row(sql, [id], |r| r.get(0)).unwrap()
    }

    /// Both harnesses end a turn in a session of its own, named like this.
    #[track_caller]
    fn stops(&self, turn: usize, held: bool) {
        for who in ["stop", "codex-stop"] {
            let text = self.hook(&format!("{who}-{turn}"));
            assert_eq!(text.contains(HELD), held, "{who} {turn}: {text:?}");
            assert!(!text.contains("-> "), "{who} {turn}: {text:?}");
        }
    }

    /// SIGKILL for the daemon that this test started, and for no other process.
    /// Only Linux has the files that prove it.
    #[cfg(target_os = "linux")]
    fn crash(&self) {
        use squeal_daemon::{
            scratch::Scratch,
            socket::{self, Request},
        };
        use std::path::Path;
        let home = self.0.root.parent().unwrap().to_owned();
        let layout = Scratch::open_live_in(&self.0.root, Some(home)).unwrap();
        let end = Instant::now() + Duration::from_secs(8);
        let owner = socket::ping(&layout, end).unwrap();
        let stats = socket::call(&layout, &owner, &Request::Stats, end);
        let pid = stats.unwrap().unwrap()["pid"].as_i64().unwrap().to_string();
        let proc = Path::new("/proc").join(&pid);
        let ours = Path::new(env!("CARGO_BIN_EXE_squeal"));
        let exe = fs::read_link(proc.join("exe")).unwrap();
        assert_eq!(exe, ours.canonicalize().unwrap());
        let args = String::from_utf8(fs::read(proc.join("cmdline")).unwrap()).unwrap();
        assert!(args.contains(self.0.root.to_str().unwrap()), "{args}");
        let kill = self.0.cmd("kill").args(["-KILL", &pid]).status();
        assert!(kill.unwrap().success());
        let lock = self.0.root.join(".git/squeal/daemon-lifetime.lock");
        until(|| fs::File::open(&lock).unwrap().try_lock().is_ok());
    }
}

/// The saved pass of a file that runs again is an answer that is not there yet,
/// also when an edit has given the file another key meanwhile.
#[test]
fn a_stop_does_not_end_on_the_pass_of_a_file_that_runs_again() {
    let b = Bed::with(REQUIRED);
    for turn in 1..=4 {
        for who in ["stop", "codex-stop"] {
            b.starts(&format!("{who}-{turn}"));
        }
    }
    b.write("x", "// next");
    b.began("x", 1);
    b.saved("x", "pass");
    b.rests();
    b.stops(1, false);
    b.hold("x", 2);
    let mut run = b.forced(2);
    b.stops(2, true);
    b.edits_x("// one more");
    b.stops(3, true);
    fs::remove_file(b.path("hold", "x", 1)).unwrap();
    b.release(2);
    run.wait().unwrap();
    b.stops(4, false);
}

/// The policy holds a turn for each known failure, also for one that runs again.
#[test]
fn a_stop_is_held_for_the_failure_of_a_file_that_runs_again() {
    let b = Bed::with(BLOCKING);
    let start = |turn| {
        for who in ["stop", "codex-stop"] {
            b.starts(&format!("{who}-{turn}"));
        }
    };
    start(0);
    b.stops(0, false);
    b.breaks("x");
    (1..=3).for_each(start);
    b.stops(1, true);
    b.hold("x", 3);
    b.0.cli(&["retry", "x.test.mjs", "--reason", "environment"], 0);
    b.began("x", 3);
    b.stops(2, true);
    b.release(3);
    b.stops(3, true);
}

/// An edit during the run: the fix is of an older text. As for each edited
/// file, it is told as that, and never as a result of the files now.
#[test]
fn a_fix_is_of_an_older_text_when_its_file_changes_during_the_run() {
    let b = Bed::new();
    b.breaks("x");
    b.told(BROKEN, &["x"]);
    b.write("x", "// repaired");
    b.saved("x", "pass");
    b.breaks("y");
    b.hold("x", 2);
    let mut run = b.forced(2);
    b.edits_x("// repaired better");
    for who in HOOKS {
        // A file that moves while a hook reads is news for the next one.
        let text: String = (0..3).map(|_| b.hook(who)).collect();
        assert_eq!(text.matches(BROKEN).count(), 1, "{who}: {text:?}");
        for fix in text.split(FIXED).skip(1) {
            assert!(fix.split("revision ").any(unsure), "{who}: {text:?}");
        }
    }
    b.silent();
    fs::remove_file(b.path("hold", "x", 1)).unwrap();
    b.release(2);
    run.wait().unwrap();
}

/// The mark of a retry whose daemon was killed does not stay.
#[cfg(target_os = "linux")]
#[test]
fn a_killed_daemon_leaves_no_file_that_runs_again() {
    let b = Bed::new();
    b.breaks("y");
    b.breaks("x");
    b.hold("x", 3);
    b.0.cli(&["retry", "x.test.mjs", "--reason", "environment"], 0);
    b.began("x", 3);
    assert_eq!(b.marks(false), 1);
    b.crash();
    // The test of the killed daemon ends by itself.
    fs::remove_file(b.path("hold", "x", 3)).unwrap();
    b.0.cli(&["start"], 0);
    until(|| b.marks(false) == 0);
    b.rests();
    assert_eq!(b.marks(false), 0);
    assert_eq!(b.told(BROKEN, &["x", "y"]), 0);
    b.write("x", "// repaired");
    b.began("x", 1);
    b.saved("x", "pass");
    b.rests();
    b.told(FIXED, &["x"]);
}

/// The file runs again in the other worktree only.
#[test]
fn a_run_in_another_worktree_changes_nothing_here() {
    let b = Bed::new();
    b.breaks("y");
    b.breaks("x");
    let user = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
    for args in [
        &["add", "-A"][..],
        &[&user[..], &["commit", "-qm", "broken"]].concat(),
        &["worktree", "add", "-q", "--detach", "../b"],
    ] {
        assert!(b.0.cmd("git").args(args).status().unwrap().success());
    }
    let other = b.0.root.join("../b").canonicalize().unwrap();
    fs::create_dir_all(other.join("node_modules")).unwrap();
    let there = |args: &[&str]| {
        let mut cmd = b.0.cmd(env!("CARGO_BIN_EXE_squeal"));
        cmd.current_dir(&other).args(args).stdout(Stdio::null());
        cmd.spawn().unwrap()
    };
    // Both fail there too, so its exit is no matter.
    there(&["run", "--all", "--wait", "30000"]).wait().unwrap();
    b.rests();
    let (next, before) = (b.runs("x") + 1, b.runs("y"));
    b.hold("x", next);
    let mut run = there(&["run", "--all", "--force", "--wait", "30000"]);
    b.alone(next, before);
    assert_eq!((b.marks(false), b.marks(true)), (1, 0));
    assert_eq!(b.told(BROKEN, &["x", "y"]), 0);
    b.new_session();
    b.release(next);
    run.wait().unwrap();
    b.silent();
}
