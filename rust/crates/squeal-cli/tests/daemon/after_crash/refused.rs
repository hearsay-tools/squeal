//! 032-711: the folder of all daemons can be gone too, with the runner of a
//! crashed one still alive. It makes that folder again with the mode of its
//! umask. What cannot be made right is told when a session starts.
use super::{Crashed, Repo, mode, seed, until};
use std::{
    fs,
    io::Write,
    os::unix::fs::{MetadataExt, chown, symlink},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

impl Repo {
    fn all_daemons(&self) -> PathBuf {
        self.runtime.join("squeal")
    }
    /// What a session start with this source tells the agent.
    fn session(&self, source: &str) -> Option<String> {
        let input = squeal_json::to_string(&squeal_json::object! {
            "cwd" => ".",
            "session_id" => "s",
            "hook_event_name" => "SessionStart", "source" => source,
        });
        let mut hook = self
            .cli()
            .args(["hook", "claude-code", "session-start"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        hook.stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = hook.wait_with_output().unwrap();
        assert!(out.status.success(), "{out:?}");
        if out.stdout.is_empty() {
            return None;
        }
        let out = squeal_json::parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
        let text = out["hookSpecificOutput"]["additionalContext"].as_str();
        Some(text.unwrap().to_owned())
    }
    /// The start fails for `why`, and so does a session, which says it.
    fn refuses(&self, why: &str) {
        self.refuses_as(why, why);
    }
    fn refuses_as(&self, shown: &str, why: &str) {
        let start = self.masked("022", &["start"]);
        assert!(!start.status.success(), "{start:?}");
        let said = String::from_utf8(start.stderr).unwrap();
        assert!(said.contains(shown), "{said}");
        for source in ["startup", "resume", "clear"] {
            assert_eq!(
                self.session(source).as_deref(),
                Some(&*format!(
                    "SQUEAL · not running: its daemon could not start ({why}), so nothing runs your tests in the background; `squeal start` tries again and shows the error"
                ))
            );
        }
        // The same session goes on: it was told.
        assert_eq!(self.session("compact"), None);
        for harness in ["claude-code", "codex"] {
            let tool = self.hook_output(harness, "s", "post-tool-use", "PostToolUse", &[]);
            assert!(tool.status.success() && tool.stdout.is_empty(), "{tool:?}");
        }
    }
    /// A hook has 1.8 s and then ends without a word. A new store takes longer
    /// where others write to the same disk, and then the next session tells it.
    fn told_in_time(&self) -> String {
        for _ in 0..10 {
            let began = Instant::now();
            if let Some(told) = self.session("startup") {
                return told;
            }
            let took = began.elapsed();
            assert!(took >= Duration::from_millis(1500), "silent after {took:?}");
        }
        panic!("ten sessions had no time: {}", self.log());
    }
    fn works(&self) {
        let told = self.told_in_time();
        assert!(told.contains("SQUEAL · registered"), "{told}");
        self.starts("022");
    }
}

fn starts_again_without_the_folder_of_all_daemons(umask: &str) {
    let c = Crashed::new(umask);
    for session_first in [true, false] {
        c.write(false);
        fs::remove_dir_all(c.repo.all_daemons()).unwrap();
        c.write(true);
        until("the orphan did not write", || c.folder.is_dir());
        let made = c.repo.all_daemons().metadata().unwrap().mode() & 0o7777;
        assert_ne!(made, 0o700);
        if session_first {
            c.repo.works();
        } else {
            thread::scope(|s| {
                for _ in 0..2 {
                    s.spawn(|| c.repo.starts(umask));
                }
            });
        }
        let healed = c.repo.all_daemons().metadata().unwrap().mode() & 0o7777;
        assert_eq!(healed, 0o700);
        c.repo.stops();
    }
}

#[test]
fn starts_again_when_the_orphan_made_the_folder_of_all_daemons_umask_002() {
    starts_again_without_the_folder_of_all_daemons("002");
}
#[test]
fn starts_again_when_the_orphan_made_the_folder_of_all_daemons_umask_022() {
    starts_again_without_the_folder_of_all_daemons("022");
}

/// Only its mode is changed: what a daemon of another version has there stays.
#[test]
fn the_folder_of_all_daemons_is_made_private_and_nothing_in_it_is_touched() {
    for bits in [0o775, 0o755, 0o500] {
        let repo = Repo::new();
        seed(&repo.root, &repo.runtime);
        let all = repo.all_daemons();
        fs::create_dir(&all).unwrap();
        fs::write(all.join("other.sock"), "other").unwrap();
        fs::create_dir(all.join("sessions-of-another")).unwrap();
        mode(&all.join("other.sock"), 0o644);
        mode(&all.join("sessions-of-another"), 0o755);
        mode(&all, bits);
        let inode = all.metadata().unwrap().ino();
        repo.works();
        let now = all.metadata().unwrap();
        assert_eq!((now.ino(), now.mode() & 0o7777), (inode, 0o700));
        let bits = |name| all.join(name).metadata().unwrap().mode() & 0o777;
        assert_eq!(
            (bits("other.sock"), bits("sessions-of-another")),
            (0o644, 0o755)
        );
        assert_eq!(fs::read(all.join("other.sock")).unwrap(), b"other");
    }
}

/// A runtime folder that is open, as `/tmp` is: the folder was open to look
/// into, but only we could write in it.
#[test]
fn below_an_open_runtime_folder_a_folder_that_only_we_could_write_is_healed() {
    for (runtime, bits) in [(0o755, 0o755), (0o775, 0o775), (0o750, 0o750)] {
        let repo = Repo::new();
        seed(&repo.root, &repo.runtime);
        let all = repo.all_daemons();
        fs::create_dir(&all).unwrap();
        mode(&repo.runtime, runtime);
        mode(&all, bits);
        repo.works();
        assert_eq!(all.metadata().unwrap().mode() & 0o7777, 0o700);
        assert_eq!(repo.runtime.metadata().unwrap().mode() & 0o7777, runtime);
    }
}

/// Others may have put something in. Then nothing is changed.
#[test]
fn below_an_open_runtime_folder_what_others_could_write_is_refused_and_told() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let all = repo.all_daemons();
    fs::create_dir(&all).unwrap();
    mode(&repo.runtime, 0o755);
    let refused = |bits| {
        mode(&all, bits);
        repo.refuses(&format!("unsafe clone layout: {}", all.display()));
        assert_eq!(all.metadata().unwrap().mode() & 0o7777, bits);
    };
    refused(0o777);
    refused(0o757);
    // A group that is not the user's own one.
    let own = all.metadata().unwrap().gid();
    let ids = Command::new("id").arg("-G").output().unwrap().stdout;
    let ids = String::from_utf8(ids).unwrap();
    let other = ids.split_whitespace().map(|id| id.parse().unwrap());
    if let Some(other) = other.into_iter().find(|id| *id != own) {
        chown(&all, None, Some(other)).unwrap();
        refused(0o775);
        chown(&all, None, Some(own)).unwrap();
    } else {
        eprintln!("not tested: this user has only one group");
    }
    mode(&all, 0o700);
    repo.works();
}

#[test]
fn a_link_for_the_folder_of_all_daemons_is_refused_and_told() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let outside = repo.runtime.join("outside");
    fs::create_dir(&outside).unwrap();
    mode(&outside, 0o775);
    symlink(&outside, repo.all_daemons()).unwrap();
    repo.refuses(&format!(
        "unsafe clone layout: {}",
        repo.all_daemons().display()
    ));
    assert_eq!(outside.metadata().unwrap().mode() & 0o7777, 0o775);
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

#[test]
fn a_runtime_folder_that_cannot_be_written_is_told() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    mode(&repo.runtime, 0o500);
    let result = std::panic::catch_unwind(|| {
        let all = repo.all_daemons();
        repo.refuses(&format!(
            "{}: Permission denied (os error 13)",
            all.display()
        ));
    });
    mode(&repo.runtime, 0o700);
    result.unwrap();
    repo.works();
}

#[test]
fn a_folder_in_place_of_the_store_is_told() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    repo.starts("022");
    repo.stops();
    let store = repo.root.join(".git/squeal/store.sqlite");
    fs::remove_file(&store).unwrap();
    fs::create_dir(&store).unwrap();
    for config in [true, false] {
        if !config {
            fs::remove_file(repo.root.join("squeal.config.json")).unwrap();
        }
        let shown = format!("unsafe store path {}", store.display());
        repo.refuses_as(&shown, &format!("unsafe clone layout: {}", store.display()));
    }
}

/// The same refusals mean nothing where Squeal was never set up.
#[test]
fn a_repository_without_squeal_is_told_nothing() {
    let repo = Repo::new();
    let all = repo.all_daemons();
    symlink(&repo.root, &all).unwrap();
    assert_eq!(repo.session("startup"), None);
    fs::write(repo.root.join(".git/commondir"), ".").unwrap();
    assert_eq!(repo.session("startup"), None);
    assert!(!repo.root.join(".git/squeal").exists());
}
