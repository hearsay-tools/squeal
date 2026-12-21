//! 032-431: a request that wakes a `whenFull: wait` stack while its walk is
//! held at the first connection. The fake ssh blocks on a file gate, so the
//! walk is in progress for as long as the test chooses, with no real guest.
use super::{Repo, seed};
use squeal_daemon::socket::{self, Request};
use squeal_json::{Value, array, object, to_string};
use std::{
    fs, io,
    io::Read,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

/// Releases the connection gate when dropped, so a failed assertion leaves no
/// blocked fake ssh behind.
struct Gate(PathBuf);
impl Gate {
    fn open(&self) {
        let _ = fs::write(self.0.join("go"), "");
    }
}
impl Drop for Gate {
    fn drop(&mut self) {
        self.open()
    }
}

/// A one-pool stack, `whenFull: wait`, on-demand, with every ssh invocation
/// held until `$HOME/go` exists. Each invocation appends its command to
/// `ssh.log` before the gate.
fn start() -> (Repo, Gate, std::ffi::OsString) {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    fs::write(repo.root.join("squeal.config.json"), r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"},"stop":{"waitMs":0}}"#).unwrap();
    commit(&repo);
    let home = &repo.runtime;
    let config = home.join(".config/squeal");
    fs::create_dir_all(&config).unwrap();
    let pool = object! {
        "target"=>"fake", "maxLeases"=>1, "runners"=>array!["node-test"],
        "lanes"=>"all", "planning"=>"remote", "whenLost"=>"not-run",
        "diskCheck"=>object!{"enabled"=>false}
    };
    let settings = object! {
        "pools"=>object!{"box"=>pool},
        "repositories"=>object!{repo.root.to_str().unwrap()=>object!{
            "start"=>"on-demand","whenFull"=>"wait","stack"=>array!["box"]}}
    };
    fs::write(config.join("pools.json"), to_string(&settings)).unwrap();
    let ssh = home.join("ssh");
    fs::write(
        &ssh,
        r#"#!/bin/sh
set -eu
for cmd; do :; done
printf '%s\n' "$cmd" >> "$HOME/ssh.log"
while [ ! -f "$HOME/go" ] && [ -d "$HOME" ]; do /bin/sleep 0.05; done
HOME="$HOME/there"
export HOME
mkdir -p "$HOME"
cd "$HOME"
exec sh -c "$cmd"
"#,
    )
    .unwrap();
    fs::set_permissions(&ssh, fs::Permissions::from_mode(0o700)).unwrap();
    let path = squeal_worktree::path_first(&ssh, std::env::var_os("PATH").as_deref()).unwrap();
    let started = repo.cli().env("PATH", &path).arg("start").output().unwrap();
    assert!(started.status.success(), "{started:?}");
    let gate = Gate(home.clone());
    (repo, gate, path)
}

fn commit(repo: &Repo) {
    for args in [
        vec!["add", "--", "squeal.config.json"],
        vec![
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.org",
            "commit",
            "-qm",
            "config",
        ],
    ] {
        let status = Command::new("git")
            .env_clear()
            .env("HOME", &repo.runtime)
            .current_dir(&repo.root)
            .args(&args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}: {status}");
    }
}

/// One CLI call, killed if it outlives `limit`: `None` means it hung.
struct Ran {
    code: Option<i32>,
    took: Duration,
    stdout: String,
    stderr: String,
}
fn bounded(repo: &Repo, args: &[&str], limit: Duration) -> Ran {
    let began = Instant::now();
    let mut child = repo
        .cli()
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let code = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status.code();
        }
        if began.elapsed() >= limit {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let took = began.elapsed();
    let (mut stdout, mut stderr) = (String::new(), String::new());
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut stdout)
        .ok();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .ok();
    Ran {
        code,
        took,
        stdout,
        stderr,
    }
}
fn json(r: &Ran) -> Value {
    squeal_json::parse(&r.stdout).unwrap_or_else(|e| panic!("{e:?}: {:?} {}", r.stdout, r.stderr))
}

/// Waits until the walk is held at the gate: the fake ssh has been entered.
fn held(repo: &Repo) {
    let log = repo.runtime.join("ssh.log");
    let by = Instant::now() + Duration::from_secs(15);
    while !log.exists() {
        assert!(Instant::now() < by, "the walk never reached the connection");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// One owner-answered `Status` call for `root`, bounded by `within`. A blocked
/// owner thread answers `TimedOut` here; the CLI hides that behind a stored
/// read, so only this call tells a stalled owner from a quiet one.
fn owner_status(repo: &Repo, root: &Path, within: Duration) -> io::Result<Duration> {
    let (layout, owner) = repo.ready();
    let id = squeal_store::layout::worktree_id_for(root).unwrap();
    let stats = super::call(&layout, &owner, Request::Stats);
    let registration = stats["roots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["worktree"] == id.as_str())
        .and_then(|r| r["registration"].as_str())
        .unwrap_or_else(|| panic!("{root:?} not registered: {stats:?}"))
        .to_owned();
    let began = Instant::now();
    let request = Request::Status {
        root: root.to_owned(),
        registration,
        // `files: false` is answered from the published compact view without
        // the owner thread; the file projection is the owner's own answer.
        files: true,
    };
    // `Busy` is an admission refusal the daemon gives at once while another
    // exclusive operation (a registration) holds it: ask again, same bound.
    loop {
        match socket::call(&layout, &owner, &request, began + within)? {
            Ok(_) => return Ok(began.elapsed()),
            Err(why) if format!("{why:?}") == "Busy" && began.elapsed() < within => {
                std::thread::sleep(Duration::from_millis(50))
            }
            Err(why) => return Err(io::Error::other(format!("{why:?}"))),
        }
    }
}

/// A linked worktree of the same clone, registered on the same daemon.
fn sibling(repo: &Repo, path: &std::ffi::OsStr) -> PathBuf {
    let linked = repo.runtime.join("sibling");
    let added = repo
        .command("git")
        .args(["worktree", "add", "--detach", "-q"])
        .arg(&linked)
        .status()
        .unwrap();
    assert!(added.success());
    let joined = repo
        .cli()
        .env("PATH", path)
        .arg("daemon")
        .arg(&linked)
        .status()
        .unwrap();
    assert!(joined.success());
    linked.canonicalize().unwrap()
}

/// The red case: a named wait during a held walk. The client must keep its
/// own deadline, and once it gave up the owner must still answer a snapshot
/// before the gate opens. After the gate opens, the same named wait resumes
/// to a pass on the remote with the inventory listed.
#[test]
fn a_named_wait_during_a_held_walk_leaves_the_owner_answering() {
    let (repo, gate, path) = start();
    let linked = sibling(&repo, &path);
    owner_status(&repo, &repo.root, Duration::from_secs(5)).unwrap();
    owner_status(&repo, &linked, Duration::from_secs(5)).unwrap();
    let snap = bounded(&repo, &["status", "--json"], Duration::from_secs(5));
    assert_eq!(snap.code, Some(0), "{}", snap.stderr);
    assert_eq!(json(&snap)["remoteState"], "dormant");
    assert!(
        !repo.runtime.join("ssh.log").exists(),
        "woke before the wait"
    );

    let wait = bounded(
        &repo,
        &["status", "--json", "--wait=1500", "x.test.mjs"],
        Duration::from_secs(10),
    );
    held(&repo);
    eprintln!(
        "named wait: code {:?} after {:?}: {} {}",
        wait.code, wait.took, wait.stdout, wait.stderr
    );
    assert_eq!(wait.code, Some(3), "the named wait outlived its deadline");
    assert!(wait.took < Duration::from_secs(5), "{:?}", wait.took);

    // The gate is still closed: the walk has not settled.
    assert!(!repo.runtime.join("go").exists());
    let own = owner_status(&repo, &repo.root, Duration::from_secs(3));
    let peer = owner_status(&repo, &linked, Duration::from_secs(3));
    eprintln!("during the held walk: owner {own:?}, sibling {peer:?}");
    assert!(
        own.is_ok(),
        "the owner stayed blocked after the client gave up: {own:?}"
    );
    assert!(
        peer.is_ok(),
        "the sibling stalled behind the held walk: {peer:?}"
    );

    gate.open();
    let pass = bounded(
        &repo,
        &["status", "--json", "--wait=20000", "x.test.mjs"],
        Duration::from_secs(25),
    );
    assert_eq!(pass.code, Some(0), "{} {}", pass.stdout, pass.stderr);
    let pass = json(&pass);
    assert_eq!(pass["selection"]["result"], "pass");
    assert_eq!(pass["testFilesListed"].as_bool(), Some(true));
}
