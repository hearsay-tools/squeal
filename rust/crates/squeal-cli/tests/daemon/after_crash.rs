//! 032-711: what a crashed daemon and its orphaned runner leave in the
//! daemon's private folder never stops a start. The orphan is a detached
//! process of a real test run. It makes its folder again as a runner makes
//! its coverage folder: recursively, with the mode its umask gives.
mod refused;
use super::{Repo, seed};
use squeal_daemon::{scratch::Scratch, socket::Request};
use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Command, Output},
    thread,
    time::{Duration, Instant},
};

/// Writes while `<home>/write` exists and ends with `<home>/end`, or after 60 s.
const ORPHAN: &str = r#"
const fs=require('node:fs'),[,,home,temp]=process.argv,by=Date.now()+60000;
const step=()=>{
  if(fs.existsSync(home+'/end')||Date.now()>by)return;
  if(fs.existsSync(home+'/write')){
    try{fs.mkdirSync(temp+'/coverage-a/.tmp',{recursive:true});
      fs.writeFileSync(temp+'/coverage-a/.tmp/coverage-'+Date.now()+'.json','{}')}catch{}
  }
  setTimeout(step,1);
};
fs.writeFileSync(home+'/orphan.part',process.pid+'\n'+temp);
fs.renameSync(home+'/orphan.part',home+'/orphan');
step();
"#;

fn name(n: usize) -> String {
    format!("registration-{n:032x}")
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let by = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < by, "{what}");
        thread::sleep(Duration::from_millis(5));
    }
}

impl Repo {
    fn masked(&self, umask: &str, args: &[&str]) -> Output {
        self.command("/bin/sh")
            .args(["-c", &format!("umask {umask}; exec \"$0\" \"$@\"")])
            .arg(env!("CARGO_BIN_EXE_squeal"))
            .args(args)
            .output()
            .unwrap()
    }
    fn starts(&self, umask: &str) {
        let out = self.masked(umask, &["start"]);
        assert!(out.status.success(), "{umask}: {out:?}\n{}", self.log());
    }
    fn stops(&self) {
        let out = self.masked("022", &["stop"]);
        assert!(out.status.success(), "{out:?}");
        self.gone();
    }
    /// The daemon's process has ended.
    fn gone(&self) {
        let lock = self.root.join(".git/squeal/daemon-lifetime.lock");
        until("the daemon did not end", || {
            fs::File::open(&lock).unwrap().try_lock().is_ok()
        });
    }
    fn owners(&self) -> PathBuf {
        let scratch = Scratch::open_live_in(&self.root, Some(self.runtime.clone())).unwrap();
        let socket = scratch.socket().unwrap();
        socket.with_file_name(format!("owners-{}", scratch.clone_id()))
    }
    /// The private folder of a daemon that is not there.
    fn left(&self) -> PathBuf {
        self.starts("022");
        self.stops();
        let owners = self.owners();
        fs::create_dir_all(&owners).unwrap();
        mode(&owners, 0o700);
        owners
    }
    fn log(&self) -> String {
        let logs = fs::read_dir(self.root.join(".git/squeal/logs"));
        logs.into_iter()
            .flatten()
            .map(|e| fs::read_to_string(e.unwrap().path()).unwrap())
            .collect()
    }
    /// Lines about folders that a start left where they were.
    fn left_lines(&self) -> usize {
        self.log().matches("earlier daemons left in ").count()
    }
    /// SIGKILL for the daemon that this test started, and for no other process.
    fn crash(&self) {
        let (layout, owner) = self.ready();
        let stats = super::call(&layout, &owner, Request::Stats);
        let pid = stats["pid"].as_i64().unwrap().to_string();
        let exe = fs::read_link(Path::new("/proc").join(&pid).join("exe")).unwrap();
        let ours = Path::new(env!("CARGO_BIN_EXE_squeal"));
        assert_eq!(exe, ours.canonicalize().unwrap());
        let args = fs::read(Path::new("/proc").join(&pid).join("cmdline")).unwrap();
        let args = String::from_utf8(args).unwrap();
        assert!(args.contains(self.root.to_str().unwrap()), "{args}");
        let kill = Command::new("kill").args(["-KILL", &pid]).status();
        assert!(kill.unwrap().success());
        self.gone();
    }
}

fn mode(path: &Path, bits: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(bits)).unwrap();
}

/// A repository whose daemon was killed during a run. The orphan is alive, and
/// the next daemon does not end it: it has not the mark of a run (032-990).
struct Crashed {
    repo: Repo,
    /// The folder of the killed registration.
    folder: PathBuf,
}

impl Crashed {
    fn new(umask: &str) -> Self {
        let repo = Repo::new();
        seed(&repo.root, &repo.runtime);
        repo.starts(umask);
        let args = ["status", "--wait", "20000", "x.test.mjs"];
        let ready = repo.cli().args(args).output().unwrap();
        assert!(ready.status.success(), "{ready:?}");
        fs::write(repo.runtime.join("write"), "").unwrap();
        fs::write(repo.runtime.join("orphan.cjs"), ORPHAN).unwrap();
        // Only the first run starts one. This run lasts until the daemon is gone.
        let home = repo.runtime.to_str().unwrap();
        let test = format!(
            "import test from 'node:test';import {{existsSync}} from 'node:fs';import {{spawn}} from 'node:child_process';
             test('edit',async()=>{{if(existsSync('{home}/orphan'))return;
             spawn(process.execPath,['{home}/orphan.cjs','{home}',process.env.TMPDIR],{{detached:true,stdio:'ignore',env:{{PATH:process.env.PATH}}}}).unref();
             await new Promise(r=>setTimeout(r,5000))}});"
        );
        fs::write(repo.root.join("x.test.mjs"), test).unwrap();
        let mark = repo.runtime.join("orphan");
        until("no run", || mark.exists());
        let text = fs::read_to_string(mark).unwrap();
        let folder = PathBuf::from(text.lines().nth(1).unwrap());
        assert_eq!(folder.parent(), Some(&*repo.owners()));
        repo.crash();
        Self { repo, folder }
    }
    fn write(&self, on: bool) {
        let file = self.repo.runtime.join("write");
        if on {
            fs::write(file, "").unwrap();
        } else {
            fs::remove_file(file).unwrap();
            thread::sleep(Duration::from_millis(50)); // A step that had begun.
        }
    }
    fn end(&self) {
        let text = fs::read_to_string(self.repo.runtime.join("orphan")).unwrap();
        let pid = Path::new("/proc").join(text.lines().next().unwrap());
        fs::write(self.repo.runtime.join("end"), "").unwrap();
        until("the orphan did not end", || !pid.exists());
    }
}
impl Drop for Crashed {
    fn drop(&mut self) {
        let _ = fs::write(self.repo.runtime.join("end"), "");
    }
}

fn starts_again_beside_its_orphan(umask: &str) {
    let c = Crashed::new(umask);
    c.repo.starts(umask);
    until("the orphan did not write", || c.folder.is_dir());
    c.repo.stops();
    // Again and again, with the orphan and without it.
    c.repo.starts(umask);
    c.repo.stops();
    c.repo.starts(umask);
    c.end();
    c.repo.stops();
    c.repo.starts(umask);
    assert!(!c.folder.exists(), "{umask}");
}

#[test]
fn starts_again_after_a_crash_during_a_run_umask_002() {
    starts_again_beside_its_orphan("002");
}
#[test]
fn starts_again_after_a_crash_during_a_run_umask_022() {
    starts_again_beside_its_orphan("022");
}
#[test]
fn starts_again_after_a_crash_during_a_run_umask_077() {
    starts_again_beside_its_orphan("077");
}

/// The daemon's end removes its private folder. An orphan that writes only
/// after it makes that folder again too.
#[test]
fn starts_again_when_the_orphan_writes_after_the_next_daemon_ended() {
    for umask in ["002", "022", "077"] {
        let c = Crashed::new(umask);
        c.write(false);
        c.repo.starts(umask);
        c.repo.stops();
        c.write(true);
        until("the orphan did not write", || c.folder.is_dir());
        c.repo.starts(umask);
    }
}

#[test]
fn two_starts_at_once_after_a_crash_both_serve() {
    let c = Crashed::new("002");
    for _ in 0..3 {
        thread::scope(|s| {
            for _ in 0..2 {
                s.spawn(|| c.repo.starts("002"));
            }
        });
        c.repo.crash();
    }
}

/// Files and folders appear in the folder while a start clears it.
#[test]
fn a_folder_that_fills_while_it_is_cleared_does_not_stop_a_start() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let owners = repo.left();
    let folder = owners.join(name(1));
    let done = std::sync::atomic::AtomicBool::new(false);
    thread::scope(|s| {
        for writer in 0..3 {
            let (folder, done) = (&folder, &done);
            s.spawn(move || {
                for n in 0.. {
                    if done.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    let dir = folder.join(format!("coverage-{writer}/{}", n % 50));
                    let _ = fs::create_dir_all(&dir);
                    let _ = fs::write(dir.join((n % 1000).to_string()), "");
                }
            });
        }
        let run = || {
            for _ in 0..5 {
                until("no folder", || folder.is_dir());
                let out = repo.masked("022", &["start"]);
                if !out.status.success() {
                    return Err(out);
                }
                repo.crash(); // Its end would remove the folder of the writers.
            }
            Ok(())
        };
        let result = run();
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        result.unwrap();
    });
    repo.starts("022");
    assert!(!folder.exists());
}

#[test]
fn a_folder_with_too_many_entries_is_cleared_over_several_starts() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let owners = repo.left();
    let folder = owners.join(name(1));
    fs::create_dir_all(folder.join("a")).unwrap();
    for n in 0..9000 {
        fs::write(folder.join("a").join(n.to_string()), "").unwrap();
    }
    repo.starts("022");
    assert!(folder.exists());
    assert_eq!(repo.left_lines(), 1, "{}", repo.log());
    repo.stops();
    repo.starts("022");
    assert!(!folder.exists());
    assert_eq!(repo.left_lines(), 1, "{}", repo.log());
}

#[test]
fn more_folders_than_worktrees_are_cleared_and_do_not_stop_a_start() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let owners = repo.left();
    for n in 0..100 {
        fs::create_dir_all(owners.join(name(n)).join("coverage-a/.tmp")).unwrap();
        mode(&owners.join(name(n)), [0o700, 0o755, 0o775, 0o500][n % 4]);
    }
    repo.starts("022");
    assert!((0..100).all(|n| !owners.join(name(n)).exists()));
    assert_eq!(repo.left_lines(), 0, "{}", repo.log());
}

/// Entries that no daemon makes: they stay, with everything behind a link.
#[test]
fn what_is_not_ours_stays_and_does_not_stop_a_start() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let owners = repo.left();
    let outside = repo.runtime.join("outside");
    fs::create_dir(&outside).unwrap();
    mode(&outside, 0o755);
    fs::write(outside.join("keep"), "kept").unwrap();
    symlink(&outside, owners.join(name(1))).unwrap();
    fs::write(owners.join(name(2)), "a file").unwrap();
    fs::create_dir(owners.join("other")).unwrap();
    // A link inside one of ours goes, and what it names stays.
    fs::create_dir(owners.join(name(3))).unwrap();
    symlink(&outside, owners.join(name(3)).join("link")).unwrap();
    for _ in 0..2 {
        repo.starts("022");
        assert_eq!(fs::read_to_string(outside.join("keep")).unwrap(), "kept");
        assert_eq!(outside.metadata().unwrap().mode() & 0o7777, 0o755);
        assert!(owners.join(name(1)).is_symlink());
        assert_eq!(fs::read_to_string(owners.join(name(2))).unwrap(), "a file");
        assert!(owners.join("other").is_dir() && !owners.join(name(3)).exists());
        repo.stops();
    }
    // One line a start, whatever was left.
    assert_eq!(repo.left_lines(), 2, "{}", repo.log());
}

/// The folder of all registrations with the mode of an orphan's umask, as an
/// installation has it that already refuses each start.
#[test]
fn a_private_folder_with_a_wrong_mode_is_healed_with_what_is_in_it() {
    for bits in [0o775, 0o755] {
        let repo = Repo::new();
        seed(&repo.root, &repo.runtime);
        let owners = repo.left();
        let reports = owners.join(name(1)).join("coverage-a/.tmp");
        fs::create_dir_all(&reports).unwrap();
        fs::write(reports.join("coverage-1.json"), "{}").unwrap();
        mode(&owners.join(name(1)), bits);
        mode(&owners, bits);
        thread::scope(|s| {
            for _ in 0..2 {
                s.spawn(|| repo.starts("022"));
            }
        });
        assert_eq!(owners.metadata().unwrap().mode() & 0o7777, 0o700);
        assert!(!owners.join(name(1)).exists());
        assert_eq!(repo.log().matches("private again").count(), 1);
        repo.stops();
        assert!(!owners.exists());
        repo.starts("022");
        assert_eq!(repo.log().matches("private again").count(), 1);
    }
}

/// The private folder itself is never followed, whatever it leads to.
#[test]
fn a_linked_private_folder_still_refuses_a_start() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let owners = repo.left();
    fs::remove_dir(&owners).unwrap();
    let outside = repo.runtime.join("outside");
    fs::create_dir_all(outside.join(name(1))).unwrap();
    symlink(&outside, &owners).unwrap();
    for bits in [0o700, 0o775] {
        mode(&outside, bits);
        assert!(!repo.masked("022", &["start"]).status.success());
        assert!(outside.join(name(1)).is_dir());
        assert_eq!(outside.metadata().unwrap().mode() & 0o7777, bits);
    }
}

/// A start that fails is told once, in the first message of a session, with
/// its reason. A tool call stays quiet.
#[test]
fn a_session_start_says_that_the_daemon_could_not_start() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let owners = repo.left();
    fs::remove_dir(&owners).unwrap();
    let outside = repo.runtime.join("outside");
    fs::create_dir(&outside).unwrap();
    symlink(&outside, &owners).unwrap();
    let why = format!("not our private folder: {}", owners.display());
    for harness in ["claude-code", "codex"] {
        let told = repo.hook(harness, "session-start", "SessionStart");
        let told = squeal_json::parse(&told).unwrap();
        assert_eq!(
            told["hookSpecificOutput"]["additionalContext"].as_str(),
            Some(&*format!(
                "SQUEAL · not running: its daemon could not start ({why}), so nothing runs your tests in the background; `squeal start` tries again and shows the error"
            ))
        );
        let tool = repo.hook_output(harness, harness, "post-tool-use", "PostToolUse", &[]);
        assert!(tool.status.success() && tool.stdout.is_empty(), "{tool:?}");
    }
    let start = repo.masked("022", &["start"]);
    let said = String::from_utf8(start.stderr).unwrap();
    assert!(said.contains(&why), "{said}");
    assert!(repo.log().contains(&why));
    // The next start that works says nothing about it.
    fs::remove_file(&owners).unwrap();
    let told = repo.hook("claude-code", "session-start", "SessionStart");
    assert!(told.contains("SQUEAL · registered"), "{told}");
}
