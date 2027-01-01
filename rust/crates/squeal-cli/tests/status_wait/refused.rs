//! 032-1392: the daemon has few places for the questions of commands and refuses
//! the next one unread. A refused wait read the whole store all the same, which
//! proves nothing without the daemon, and came back a second later. With many
//! waits that took the processor from the daemon which all of them waited for.
use super::{
    Repo,
    boundary::spawn_via,
    pace::finish,
    relay::{CHECKPOINT, Instead, REFRESH, Relay, STATUS},
};
use squeal_daemon::socket::Refusal;
use squeal_json::parse;
use std::{fs, thread::sleep, time::Duration};

fn at(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// The worktree's only test has passed, and its daemon runs.
fn passed() -> (Repo, std::process::Child) {
    let r = Repo::new();
    let daemon = r.start();
    r.status(&["--wait", "20000", "x.test.mjs"], 0);
    (r, daemon)
}

/// All places for the questions of a look are taken until then.
fn taken(r: &Repo, until: Duration) -> Relay {
    Relay::replying(r, move |c, _| {
        ([STATUS, REFRESH, CHECKPOINT].contains(&c.tag) && c.at < until)
            .then_some(Instead::Refuse(Refusal::Busy))
    })
}

fn reads(stderr: &str) -> i64 {
    let timing = stderr.lines().find_map(|l| {
        let found = parse(l).ok()?;
        found["slowStatusCall"]["readCount"].as_i64()
    });
    timing.unwrap_or_else(|| panic!("no timing record: {stderr}"))
}

#[test]
fn a_refused_wait_asks_again_reads_no_store_and_answers_once_a_place_is_free() {
    let (r, mut daemon) = passed();
    let free = at(8000);
    let relay = taken(&r, free);
    let (child, _) = spawn_via(&r, &relay, &["--wait=30000", "x.test.mjs"]);
    let (code, v, stderr) = finish(child);
    let ended = relay.elapsed();
    let why = format!(
        "ended at {ended:?}, calls:{}\n{stderr}\n{v}",
        relay.timeline()
    );
    assert_eq!(code, Some(0), "{why}");
    assert_eq!(v["selection"]["outcome"], "settled", "{why}");
    assert!(ended < free + at(1000), "{why}");
    let asked = relay.calls();
    let asked = asked.iter().filter(|c| c.tag == REFRESH && c.at < free);
    assert!(asked.count() >= 20, "{why}");
    // One look in full at the start and the one that ends the wait.
    assert!(reads(&stderr) <= 5, "{} reads: {why}", reads(&stderr));
    r.stop();
    daemon.wait().unwrap();
}

/// Only its own word that it is busy keeps a wait from a look in full.
#[test]
fn a_daemon_that_dies_while_it_refuses_is_told_as_gone() {
    let (r, mut daemon) = passed();
    let relay = taken(&r, at(60_000));
    let (child, _) = spawn_via(&r, &relay, &["--wait=6000", "x.test.mjs"]);
    sleep(at(2500));
    daemon.kill().unwrap();
    daemon.wait().unwrap();
    // The relay would still listen in its place.
    for socket in fs::read_dir(relay.runtime().join("squeal")).unwrap() {
        fs::remove_file(socket.unwrap().path()).unwrap();
    }
    let (code, v, stderr) = finish(child);
    let ended = relay.elapsed();
    let why = format!(
        "ended at {ended:?}, calls:{}\n{stderr}\n{v}",
        relay.timeline()
    );
    assert_eq!(code, Some(3), "{why}");
    assert_eq!(v["daemon"]["state"], "down", "{why}");
    assert_eq!(v["selection"]["result"], "none", "{why}");
    assert!(ended < at(8000), "{why}");
}

/// The store still has the pass of before the edit, and nobody took it back.
#[test]
fn an_edit_while_the_daemon_refuses_makes_no_old_pass_current() {
    let (r, mut daemon) = passed();
    let relay = taken(&r, at(60_000));
    let (child, _) = spawn_via(&r, &relay, &["--wait=6000", "x.test.mjs"]);
    sleep(at(2000));
    fs::write(
        r.root.join("x.test.mjs"),
        "import test from 'node:test';test('t',()=>{throw Error('new')});\n",
    )
    .unwrap();
    let (code, v, stderr) = finish(child);
    let why = format!("calls:{}\n{stderr}\n{v}", relay.timeline());
    assert_eq!(code, Some(3), "{why}");
    let sel = &v["selection"];
    assert_eq!(sel["result"], "none", "{why}");
    // The daemon goes on with its work, so the store can have the new failure.
    let file = &sel["testFiles"][0];
    let old = file["state"] == "current" && file["verdict"] == "pass";
    assert!(!old, "{why}");
    r.stop();
    daemon.wait().unwrap();
}
