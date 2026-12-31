use super::*;
use std::os::unix::fs::PermissionsExt;

fn dormant(r: Repo, planning: &str) -> Repo {
    let path = crate::daemon::remote::configure(&r.root, &r.home, planning);
    let started = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .env("PATH", path)
        .arg("start")
        .output()
        .unwrap();
    assert!(started.status.success(), "{started:?}");
    r
}

#[test]
fn a_cold_named_wait_wakes_before_discovery() {
    let r = dormant(Repo::new(), "local");
    let verdict = r.status(&["--wait=15000", "x.test.mjs"], 0);
    assert!(r.home.join("ssh.log").exists());
    assert_eq!(verdict["selection"]["result"], "pass");
    assert_eq!(verdict["testFilesListed"].as_bool(), Some(true));
}

/// Every connection to the machine starts with one call of `ssh`.
fn asked(r: &Repo) -> usize {
    let log = fs::read_to_string(r.home.join("ssh.log")).unwrap_or_default();
    log.lines().count()
}

/// 032-1282: nothing could be listed, as the machine did not answer. Each wait
/// asks it once, not only the time of its next try.
#[test]
fn a_wait_or_a_run_asks_a_machine_that_is_back() {
    for run in [false, true] {
        let r = Repo::new();
        fs::write(r.home.join("gone"), "").unwrap();
        let r = dormant(r, "remote");
        for n in 1..=3 {
            let none = r.status(&["--wait=10000", "x.test.mjs"], 3);
            assert_eq!(none["testFilesListed"].as_bool(), Some(false), "{none}");
            assert_eq!(asked(&r), n);
        }
        fs::remove_file(r.home.join("gone")).unwrap();
        if run {
            r.run(&["run", "tests", "--wait=15000", "x.test.mjs"], 0);
        } else {
            let verdict = r.status(&["--wait=15000", "x.test.mjs"], 0);
            assert_eq!(verdict["selection"]["result"], "pass", "{verdict}");
        }
    }
}

/// It has answered: its Node is another one. A wait does not start
/// another host there for the same answer, and a run does.
#[test]
fn a_wait_does_not_ask_a_machine_that_refused() {
    let r = Repo::new();
    let paths = std::env::var_os("PATH").unwrap();
    let mut nodes = std::env::split_paths(&paths).map(|dir| dir.join("node"));
    let node = nodes.find(|path| path.is_file()).unwrap();
    let older = r.home.join("older");
    fs::create_dir(&older).unwrap();
    let says = older.join("says.cjs");
    let text = "Object.defineProperty(process,'version',{value:'v22.99.0'});";
    fs::write(&says, text).unwrap();
    let text = format!(
        "#!/bin/sh\nexec '{}' --require '{}' \"$@\"\n",
        node.display(),
        says.display()
    );
    fs::write(older.join("node"), text).unwrap();
    fs::set_permissions(older.join("node"), fs::Permissions::from_mode(0o700)).unwrap();
    let r = dormant(r, "remote");
    let wait = || r.status(&["--wait=10000", "x.test.mjs"], 3);
    let first = wait();
    let remote = first["remote"].as_str().unwrap_or_default();
    assert!(remote.contains("refused"), "{first}");
    let before = asked(&r);
    for _ in 0..3 {
        wait();
        assert_eq!(asked(&r), before);
    }
    let mut run = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    let run = run.args(["run", "tests", "--wait=3000", "x.test.mjs"]);
    assert!(!run.output().unwrap().status.success());
    assert!(asked(&r) > before);
}

#[test]
fn an_awake_remote_gets_time_to_confirm_a_stored_result() {
    let r = guard::configure_lookup();
    fs::write(r.home.join("slow-list"), "").unwrap();
    let r = dormant(r, "remote");
    let file = r.root.join("x.test.mjs");
    fs::write(
        &file,
        "import test from 'node:test'; test('edit',()=>{throw Error('broken')});",
    )
    .unwrap();
    let fail = r.status(&["--wait=15000", "x.test.mjs"], 1);
    assert_eq!(fail["selection"]["result"], "fail");
    fs::write(&file, "import test from 'node:test'; test('edit',()=>{});").unwrap();
    let pass = r.status(&["--wait=15000", "x.test.mjs"], 0);
    assert_eq!(pass["selection"]["result"], "pass");
    assert!(pass["revision"].as_i64().unwrap() > fail["revision"].as_i64().unwrap());

    // A compact read compares the saved publication with disk. It should
    // not need another full routed walk, even with a long deadline.
    let listings = r.home.join("listings");
    let before = fs::metadata(&listings).unwrap().len();
    let text = r.run(&["status", "--wait=10000", "--full", "x.test.mjs"], 0);
    assert_eq!(fs::metadata(listings).unwrap().len(), before);
    assert!(text.contains("each with a current result"), "{text}");
    assert!(!text.contains("no verdict"), "{text}");

    // The stored pass alone is still insufficient if the real deadline wins.
    fs::write(
        &file,
        "import test from 'node:test'; test('new',()=>{throw Error('new')});",
    )
    .unwrap();
    let short = r.status(&["--wait=250", "x.test.mjs"], 3);
    assert_eq!(short["selection"]["outcome"], "timeout");
    assert_eq!(short["selection"]["result"], "none");
}

#[test]
fn snapshots_and_unrelated_paths_leave_the_remote_dormant() {
    let r = dormant(Repo::new(), "local");
    let log = r.home.join("ssh.log");
    let plain = r.status(&[], 0);
    assert_eq!(plain["daemon"]["state"], "alive");
    assert_eq!(plain["outstanding"][0]["standing"]["kind"], "listing");
    let snapshot = r.status(&["x.test.mjs"], 3);
    assert_eq!(snapshot["remoteState"], "dormant");
    assert_eq!(snapshot["testFilesListed"].as_bool(), Some(false));
    assert_eq!(snapshot["selection"]["outcome"], "snapshot");
    r.status(&["--wait=500", "README.md"], 3);
    assert!(!log.exists());
    r.status(&["--wait=300"], 0);
    assert!(!log.exists());
}

/// Nothing runs by itself beside a dormant remote, so its known queue ends the wait.
#[test]
fn a_pathless_wait_beside_a_dormant_remote_is_quiet() {
    let r = dormant(Repo::new(), "local");
    r.status(&["--wait=15000", "x.test.mjs"], 0);
    // The daemon closes the wait's request a moment after its result. One that
    // is still open would wake the remote for the next daemon.
    let end = Instant::now() + Duration::from_secs(15);
    while !r.status(&[], 0)["pendingRetries"].is_null() {
        assert!(Instant::now() < end, "the request stays open");
        std::thread::sleep(Duration::from_millis(20));
    }
    r.stop();
    let r = dormant(r, "local");
    let v = r.status(&["--wait=20000"], 0);
    assert_eq!(v["remoteState"], "dormant", "{v}");
    assert_eq!(v["testFileCounts"]["current"], Value::Int(1), "{v}");
    assert_eq!(v["wait"]["outcome"], "quiet", "{v}");
    assert!(v["queueUnknown"].is_null(), "{v}");
}
