//! 032-713: the folder with the daemon's socket is deleted, by a cleaner or at
//! the last logout. No client reaches that daemon again, so it ends, and the
//! next start or hook has a new one.
use super::*;
use std::{os::unix::fs::PermissionsExt, thread};

/// Stable 0.1.812 has a daemon again after 13 s.
const BACK: Duration = Duration::from_secs(13);

pub(super) struct Bed {
    pub(super) r: Repo,
    pub(super) runtime: PathBuf,
    /// Or the folder is below `/tmp`, as without `XDG_RUNTIME_DIR`.
    xdg: bool,
    umask: &'static str,
}
impl Bed {
    fn new(test: &str) -> Self {
        Self::of(test, true, "022")
    }
    pub(super) fn of(test: &str, xdg: bool, umask: &'static str) -> Self {
        let r = Repo::new();
        let config = r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"coverage":{"enabled":false}}"#;
        fs::write(r.root.join("squeal.config.json"), config).unwrap();
        fs::write(r.root.join("x.test.mjs"), test).unwrap();
        let bed = Self {
            runtime: r.temp.path().canonicalize().unwrap().join("run"),
            r,
            xdg,
            umask,
        };
        bed.login();
        bed.starts();
        bed
    }
    /// The runtime folder of a user who logs in.
    fn login(&self) {
        fs::create_dir(&self.runtime).unwrap();
        mode(&self.runtime, 0o700);
    }
    /// The folder of all daemons.
    pub(super) fn folder(&self) -> PathBuf {
        match self.xdg {
            true => self.runtime.join("squeal"),
            false => PathBuf::from(format!("/tmp/squeal-{}", squeal_presence::host::uid())),
        }
    }
    /// A build for tests refuses to run without `XDG_RUNTIME_DIR`. No socket
    /// fits in this one, so it has the same effect.
    fn too_long(&self) -> PathBuf {
        let dir = self.runtime.with_file_name("x".repeat(100));
        fs::create_dir_all(&dir).unwrap();
        mode(&dir, 0o700);
        dir
    }
    pub(super) fn cli(&self) -> Command {
        let mut cmd = self.r.cmd("/bin/sh");
        cmd.args(["-c", &format!("umask {}; exec \"$0\" \"$@\"", self.umask)])
            .arg(env!("CARGO_BIN_EXE_squeal"))
            .env("XDG_RUNTIME_DIR", &self.runtime);
        if !self.xdg {
            cmd.env("XDG_RUNTIME_DIR", self.too_long());
        }
        cmd
    }
    pub(super) fn starts(&self) {
        let began = Instant::now();
        let out = self.cli().arg("start").output().unwrap();
        assert!(out.status.success(), "{out:?}\n{}", self.log());
        assert!(began.elapsed() < BACK, "{:?}", began.elapsed());
    }
    pub(super) fn daemon(&self) -> String {
        let s =
            Scratch::open_live_in(&self.r.root, self.xdg.then(|| self.runtime.clone())).unwrap();
        let end = Instant::now() + Duration::from_secs(5);
        socket::ping(&s, end).unwrap().incarnation
    }
    pub(super) fn passes(&self) {
        let args = ["status", "--wait", "40000", "x.test.mjs"];
        let out = self.cli().args(args).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("each with a current result"), "{out:?}");
    }
    pub(super) fn runs(&self) -> usize {
        fs::read_to_string(self.r.temp.path().join("runs")).map_or(0, |s| s.len())
    }
    pub(super) fn clone_id(&self) -> String {
        let common = self.r.root.join(".git");
        squeal_store::layout::clone_id_of(common.to_str().unwrap())
    }
    /// What the next hook says.
    pub(super) fn tool_call(&self) -> String {
        let mut cmd = self.cli();
        cmd.args(["hook", "claude-code", "post-tool-batch"]);
        let mut hook = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let event = concat!(
            r#"{"cwd":".","#,
            r#""session_id":"s","hook_event_name":"PostToolBatch","tool_calls":[]}"#
        );
        let mut input = hook.stdin.take().unwrap();
        input.write_all(event.as_bytes()).unwrap();
        drop(input);
        let out = hook.wait_with_output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    }
    pub(super) fn log(&self) -> String {
        let logs = fs::read_dir(self.r.dir.join("logs"));
        logs.into_iter()
            .flatten()
            .map(|e| fs::read_to_string(e.unwrap().path()).unwrap())
            .collect()
    }
}
impl Drop for Bed {
    fn drop(&mut self) {
        let _ = self.cli().args(["stop", "--until-start"]).output();
    }
}

pub(super) fn mode(path: &std::path::Path, bits: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(bits)).unwrap();
}
#[track_caller]
pub(super) fn until(mut ready: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !ready() {
        assert!(Instant::now() < end, "still waiting");
        thread::sleep(Duration::from_millis(10));
    }
}
/// Each run leaves one byte, and lasts `ms`.
pub(super) fn test(ms: u32) -> String {
    format!(
        "import t from 'node:test';import {{appendFileSync as a,writeFileSync as w}} from 'node:fs';import {{tmpdir}} from 'node:os';
         t('x',async()=>{{a(process.env.HOME+'/runs','x');await new Promise(r=>setTimeout(r,{ms}));w(tmpdir()+'/file','')}});"
    )
}

#[test]
fn a_daemon_at_rest_without_its_folder_makes_way_for_the_next() {
    for with_parent in [false, true] {
        let bed = Bed::new(&test(0));
        bed.passes();
        let (old, runs) = (bed.daemon(), bed.runs());
        if with_parent {
            fs::remove_dir_all(&bed.runtime).unwrap();
            bed.login();
        } else {
            fs::remove_dir_all(bed.runtime.join("squeal")).unwrap();
        }
        bed.starts();
        assert_ne!(bed.daemon(), old);
        bed.passes();
        assert_eq!(bed.runs(), runs, "a saved result was lost");
        assert!(!bed.log().contains("ended with an error"), "{}", bed.log());
    }
}

#[test]
fn two_starts_at_once_join_one_new_daemon() {
    let bed = Bed::new(&test(0));
    let old = bed.daemon();
    fs::remove_dir_all(bed.runtime.join("squeal")).unwrap();
    let seen: Vec<_> = thread::scope(|s| {
        let start = || {
            bed.starts();
            bed.daemon()
        };
        let both = [s.spawn(start), s.spawn(start)];
        both.map(|one| one.join().unwrap()).into()
    });
    assert_eq!(seen[0], seen[1]);
    assert_ne!(seen[0], old);
}

/// The run lost its temporary folder too: what it says is not a result.
#[test]
fn a_run_without_its_folder_ends_and_is_run_again() {
    // One ends before the daemon does, the other lasts longer.
    for (with_parent, ms) in [(false, 700), (false, 9000), (true, 700), (true, 9000)] {
        let bed = Bed::new(&test(0));
        bed.passes();
        let runs = bed.runs();
        fs::write(bed.r.root.join("x.test.mjs"), test(ms)).unwrap();
        until(|| bed.runs() > runs);
        if with_parent {
            fs::remove_dir_all(&bed.runtime).unwrap();
            bed.login();
        } else {
            fs::remove_dir_all(bed.runtime.join("squeal")).unwrap();
        }
        bed.starts();
        // By itself: nobody asked for it.
        until(|| bed.runs() == runs + 2);
        bed.passes();
        assert_eq!(bed.runs(), runs + 2, "{ms}");
        assert!(!bed.log().contains("ended with an error"), "{}", bed.log());
    }
}

/// The socket is still there, but no run can have a temporary folder.
#[test]
fn a_daemon_that_lost_only_its_temporary_folders_ends_too() {
    for ms in [0, 700] {
        let bed = Bed::new(&test(0));
        bed.passes();
        let (old, runs) = (bed.daemon(), bed.runs());
        if ms > 0 {
            fs::write(bed.r.root.join("x.test.mjs"), test(ms)).unwrap();
            until(|| bed.runs() > runs);
        }
        let folder = fs::read_dir(bed.runtime.join("squeal")).unwrap();
        let mut owners = folder.map(|e| e.unwrap().path());
        let owners = owners.find(|p| p.to_string_lossy().contains("/owners-"));
        fs::remove_dir_all(owners.unwrap()).unwrap();
        let socket = bed.runtime.join("squeal");
        until(|| {
            let names = fs::read_dir(&socket).unwrap();
            let mut names = names.map(|e| e.unwrap().path());
            !names.any(|p| p.extension().is_some_and(|x| x == "sock"))
        });
        bed.starts();
        assert_ne!(bed.daemon(), old);
        let want = runs + if ms > 0 { 2 } else { 0 };
        until(|| bed.runs() == want);
        bed.passes();
        assert_eq!(bed.runs(), want);
        assert!(!bed.log().contains("ended with an error"), "{}", bed.log());
    }
}

/// A folder that cannot be read, or is away for a moment, proves nothing.
#[test]
fn a_daemon_stays_while_its_folder_cannot_be_looked_at() {
    let bed = Bed::new(&test(0));
    let old = bed.daemon();
    let folder = bed.runtime.join("squeal");
    mode(&folder, 0);
    thread::sleep(Duration::from_secs(8));
    mode(&folder, 0o700);
    assert_eq!(bed.daemon(), old);
    let away = bed.runtime.join("away");
    fs::rename(&folder, &away).unwrap();
    thread::sleep(Duration::from_millis(500));
    fs::rename(&away, &folder).unwrap();
    thread::sleep(Duration::from_secs(4));
    assert_eq!(bed.daemon(), old);
}

/// It hears nothing, so all that a start can do is to say who it is.
#[test]
fn a_start_that_waited_in_vain_names_the_process_that_holds_the_lock() {
    let bed = Bed::new(&test(0));
    assert!(bed.cli().arg("stop").status().unwrap().success());
    let lock = bed.r.dir.join("daemon-lifetime.lock");
    let held = fs::File::open(&lock).unwrap();
    let end = Instant::now() + BACK;
    while held.try_lock().is_err() {
        assert!(Instant::now() < end);
        thread::sleep(Duration::from_millis(20));
    }
    let out = bed.cli().arg("start").output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let said = String::from_utf8(out.stderr).unwrap();
    let pid = std::process::id();
    let want = format!("pid {pid} holds the lock of its daemon and does not answer");
    assert!(said.contains(&want), "{said}");
}
