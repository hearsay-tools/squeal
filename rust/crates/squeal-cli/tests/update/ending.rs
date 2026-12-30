//! 032-1236: the daemon of a deleted worktree lets go of its lock and then
//! ends. A switch that looks in between waits for it and lists again.
use super::{live::Repo, removed::has_node, *};
use std::{
    io::{BufRead, BufReader, Read},
    process::Stdio,
    time::{Duration, Instant},
};

/// Holds a 0.1 daemon's lock and socket until it is told, then lives on
/// without them. macOS lists no open files: there the socket names a daemon.
const DAEMON: &str = r#"import { closeSync, existsSync, openSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
const { LOCK, SOCK, LET_GO, HELD, LINGER } = process.env;
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const fd = openSync(LOCK, "r");
const server = createServer((socket) => socket.end());
await new Promise((done) => server.listen(SOCK, done));
writeFileSync(HELD, "");
for (const until = Date.now() + 60000; !existsSync(LET_GO) && Date.now() < until; ) await wait(5);
server.close();
closeSync(fd);
await wait(Number(LINGER));
"#;

/// The switch's exit code, its output and whether it changed the installation.
fn switch(linger: Duration) -> (Option<i32>, String, bool) {
    let tmp = temp();
    beside(tmp.path(), linger, || ())
}

/// `meanwhile` runs once the daemon let go.
fn beside(home: &Path, linger: Duration, meanwhile: impl FnOnce()) -> (Option<i32>, String, bool) {
    fixture::release(home, "0.2.0");
    let repo = Repo::new(home, "a clone");
    let locks = repo.root.join(".git/squeal/locks");
    fs::create_dir_all(&locks).unwrap();
    let id = squeal_store::layout::worktree_id_of_real_path(repo.root.to_str().unwrap());
    let lock = locks.join(format!("{id}.sqlite"));
    fs::write(&lock, "").unwrap();
    let script = home.join("squeal.mjs");
    fs::write(&script, DAEMON).unwrap();
    let [held, let_go] = ["held", "let-go"].map(|name| home.join(name));
    let mut daemon = isolated(home, "node")
        .arg(&script)
        .arg("daemon")
        .arg(&repo.root)
        .env("LOCK", &lock)
        .env("SOCK", home.join(format!("run/squeal-{id}.sock")))
        .env("HELD", &held)
        .env("LET_GO", &let_go)
        .env("LINGER", linger.as_millis().to_string())
        .spawn()
        .unwrap();
    let end = Instant::now() + Duration::from_secs(15);
    while !held.exists() {
        assert!(Instant::now() < end, "it did not start");
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut child = isolated(home, BIN)
        .args(["update", "--yes"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let line = format!("TS daemon PID {}: ", daemon.id());
    let mut text = String::new();
    while !text.contains(&line) {
        assert!(out.read_line(&mut text).unwrap() > 0, "{text}");
    }
    fs::write(let_go, "").unwrap();
    // Reap it, or its zombie keeps the PID.
    let reaper = std::thread::spawn(move || {
        while daemon.try_wait().unwrap().is_none() {
            if Instant::now() >= end + Duration::from_secs(15) {
                daemon.kill().unwrap();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    meanwhile();
    out.read_to_string(&mut text).unwrap();
    let result = child.wait_with_output().unwrap();
    text += &String::from_utf8_lossy(&result.stderr);
    let switched = home.join("native/current").is_symlink();
    reaper.join().unwrap();
    (result.status.code(), text, switched)
}

#[test]
fn a_daemon_that_is_ending_makes_the_switch_list_again() {
    if !has_node() {
        return;
    }
    let (code, output, switched) = switch(Duration::from_millis(1500));
    assert_eq!((code, switched), (Some(0), true), "{output}");
    assert!(output.contains("retrying (2/3)"), "{output}");
}

#[test]
fn a_daemon_that_only_let_go_of_its_lock_refuses_the_switch() {
    if !has_node() {
        return;
    }
    let (code, output, switched) = switch(Duration::from_secs(12));
    assert_eq!((code, switched), (Some(1), false), "{output}");
    assert!(output.contains("daemon inventory changed"), "{output}");
}

/// As install.sh: another clone of the list gets a new name during that wait.
/// Its daemon is frozen, for one that runs sees the name and ends by itself.
#[test]
fn a_clone_renamed_during_the_wait_refuses_the_switch() {
    if !has_node() {
        return;
    }
    let tmp = temp();
    let home = tmp.path();
    let other = Repo::new(home, "other");
    let mut daemon = other
        .cmd(BIN)
        .arg("--serve-live")
        .arg(other.root.join(".git"))
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let end = Instant::now() + Duration::from_secs(15);
    while !fs::read_dir(home.join("run/squeal")).is_ok_and(|dir| {
        dir.flatten()
            .any(|e| e.path().extension().is_some_and(|e| e == "sock"))
    }) {
        assert!(Instant::now() < end, "it did not start");
        std::thread::sleep(Duration::from_millis(20));
    }
    let pid = daemon.id().to_string();
    let (code, output, switched) = beside(home, Duration::from_secs(3), || {
        std::thread::sleep(Duration::from_millis(1500));
        ok(Command::new("kill").args(["-STOP", &pid]));
        fs::rename(&other.root, home.join("moved")).unwrap();
    });
    daemon.kill().unwrap();
    daemon.wait().unwrap();
    assert_eq!((code, switched), (Some(1), false), "{output}");
    assert!(
        output.contains(&format!("native clone daemon PID {pid}: ")),
        "{output}"
    );
    assert!(
        output.contains("its repository is now at") || output.contains("moved during the switch"),
        "{output}"
    );
}
