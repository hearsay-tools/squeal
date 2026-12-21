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

/// Runs started for this repository, from its store.
fn runs(repo: &Repo) -> i64 {
    let db = rusqlite::Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap();
    db.query_row("SELECT count(*) FROM runs", [], |r| r.get(0))
        .unwrap()
}

/// A dormant start with a sibling, both owners answering, nothing walked yet.
fn dormant() -> (Repo, Gate, PathBuf) {
    let (repo, gate, path) = start();
    let linked = sibling(&repo, &path);
    owner_status(&repo, &repo.root, Duration::from_secs(5)).unwrap();
    owner_status(&repo, &linked, Duration::from_secs(5)).unwrap();
    let snap = bounded(&repo, &["status", "--json"], Duration::from_secs(5));
    assert_eq!(snap.code, Some(0), "{}", snap.stderr);
    assert_eq!(json(&snap)["remoteState"], "dormant");
    assert!(
        !repo.runtime.join("ssh.log").exists(),
        "woke before the request"
    );
    (repo, gate, linked)
}

/// `client` wakes the stack and is held at the gate. It must end by its own
/// deadline with no verdict, and then, gate still closed, the owner and its
/// sibling must both answer. After the gate opens the named wait resumes to
/// a pass with the inventory listed, from one run that is not replayed. A
/// client that `owes` its file leaves it with the owner, which runs it once
/// bound with no further client traffic.
fn held_request(client: &[&str], code: i32, owes: bool) {
    let (repo, gate, linked) = dormant();
    let asked = bounded(&repo, client, Duration::from_secs(10));
    eprintln!(
        "{client:?}: code {:?} after {:?}\n{}\n{}",
        asked.code, asked.took, asked.stdout, asked.stderr
    );
    held(&repo);
    assert_eq!(asked.code, Some(code), "{client:?} outlived its deadline");
    assert!(asked.took < Duration::from_secs(5), "{:?}", asked.took);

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
    assert_eq!(runs(&repo), 0, "a run started before the walk bound");

    gate.open();
    if owes {
        let by = Instant::now() + Duration::from_secs(15);
        while runs(&repo) == 0 {
            assert!(
                Instant::now() < by,
                "the bound owner never ran the owed file"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    let pass = bounded(
        &repo,
        &["status", "--json", "--wait=20000", "x.test.mjs"],
        Duration::from_secs(25),
    );
    assert_eq!(pass.code, Some(0), "{} {}", pass.stdout, pass.stderr);
    let pass = json(&pass);
    assert_eq!(pass["selection"]["result"], "pass");
    assert_eq!(pass["testFilesListed"].as_bool(), Some(true));
    assert_eq!(runs(&repo), 1);
    let again = bounded(
        &repo,
        &["status", "--json", "--wait=5000", "x.test.mjs"],
        Duration::from_secs(10),
    );
    assert_eq!(again.code, Some(0), "{}", again.stderr);
    assert_eq!(runs(&repo), 1, "the held request was replayed");
}

#[test]
fn a_named_wait_during_a_held_walk_leaves_the_owner_answering() {
    held_request(&["status", "--json", "--wait=1500", "x.test.mjs"], 3, true)
}

#[test]
fn a_manual_run_during_a_held_walk_leaves_the_owner_answering() {
    held_request(&["run", "tests", "x.test.mjs", "--wait", "1500"], 3, false)
}

/// Control: a slow walk that does connect still answers the named wait that
/// woke it, within that wait's own deadline.
#[test]
fn a_slow_walk_that_connects_answers_the_waiting_request() {
    let (repo, gate, linked) = dormant();
    let opener = {
        let home = repo.runtime.clone();
        std::thread::spawn(move || {
            let log = home.join("ssh.log");
            while !log.exists() {
                std::thread::sleep(Duration::from_millis(20));
            }
            std::thread::sleep(Duration::from_millis(1200));
            fs::write(home.join("go"), "").unwrap();
        })
    };
    let pass = bounded(
        &repo,
        &["status", "--json", "--wait=20000", "x.test.mjs"],
        Duration::from_secs(25),
    );
    opener.join().unwrap();
    eprintln!("slow walk: code {:?} after {:?}", pass.code, pass.took);
    assert_eq!(pass.code, Some(0), "{} {}", pass.stdout, pass.stderr);
    assert!(pass.took > Duration::from_millis(1200), "{:?}", pass.took);
    assert_eq!(json(&pass)["selection"]["result"], "pass");
    owner_status(&repo, &linked, Duration::from_secs(3)).unwrap();
    assert_eq!(runs(&repo), 1);
    drop(gate);
}

/// A stop during a held walk ends the owner in bounded time, also with a
/// run's reach-now job still waiting on the walk, and a new owner for the
/// same worktree starts dormant and answers.
fn stop_during_a_held_walk(client: &[&str]) {
    let (repo, gate, _linked) = dormant();
    let asked = bounded(&repo, client, Duration::from_secs(10));
    held(&repo);
    assert_eq!(asked.code, Some(3), "{}", asked.stderr);
    let stop = bounded(&repo, &["stop"], Duration::from_secs(20));
    eprintln!(
        "{client:?} then stop during a held walk: code {:?} after {:?}\n{}",
        stop.code, stop.took, stop.stderr
    );
    assert_eq!(stop.code, Some(0), "{} {}", stop.stdout, stop.stderr);
    drop(gate);
    let started = bounded(&repo, &["start"], Duration::from_secs(20));
    assert_eq!(started.code, Some(0), "{}", started.stderr);
    owner_status(&repo, &repo.root, Duration::from_secs(5)).unwrap();
}

#[test]
fn a_stop_during_a_held_walk_ends_and_a_new_owner_answers() {
    stop_during_a_held_walk(&["status", "--json", "--wait=1500", "x.test.mjs"])
}

#[test]
fn a_stop_with_a_waiting_run_job_ends_and_a_new_owner_answers() {
    stop_during_a_held_walk(&["run", "tests", "x.test.mjs", "--wait", "1500"])
}

/// More short clients than the desk keeps live jobs (8): each ends by its own
/// deadline, the owner keeps answering, and the walk's success still reaches
/// the next named wait with a single run.
#[test]
fn many_short_clients_during_a_held_walk_still_make_progress() {
    let (repo, gate, _linked) = dormant();
    for i in 0..12 {
        let client: &[&str] = if i % 3 == 2 {
            &["status", "--json", "--wait=300", "x.test.mjs"]
        } else {
            &["run", "tests", "x.test.mjs", "--wait", "300"]
        };
        let asked = bounded(&repo, client, Duration::from_secs(10));
        eprintln!(
            "short client {i}: code {:?} after {:?}",
            asked.code, asked.took
        );
        assert_eq!(asked.code, Some(3), "{client:?}: {}", asked.stderr);
        assert!(asked.took < Duration::from_secs(3), "{:?}", asked.took);
    }
    held(&repo);
    owner_status(&repo, &repo.root, Duration::from_secs(3)).unwrap();
    gate.open();
    let pass = bounded(
        &repo,
        &["run", "tests", "x.test.mjs", "--wait", "20000"],
        Duration::from_secs(25),
    );
    eprintln!(
        "run after the gate: code {:?} after {:?}\n{}\n{}",
        pass.code, pass.took, pass.stdout, pass.stderr
    );
    assert_eq!(pass.code, Some(0), "{} {}", pass.stdout, pass.stderr);
    assert_eq!(runs(&repo), 1);
}
