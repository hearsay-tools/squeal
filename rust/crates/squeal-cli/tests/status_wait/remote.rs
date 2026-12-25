use super::*;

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
