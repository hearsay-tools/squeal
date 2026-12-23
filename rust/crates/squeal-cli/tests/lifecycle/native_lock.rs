//! 032-436: a registered native root holds its legacy lock
//! (`locks/<id>.sqlite`, 001 D10) so stable probes in other clones read it
//! as `unknown`. Start and stop recognise their own native owner as the
//! holder, by its own row under the answering incarnation; a sibling's
//! registration is no evidence, so a foreign holder still waits.
use super::*;

/// Stable `lockFree`: missing or free is `false`.
fn held(r: &Repo) -> bool {
    let path = r.dir.join(format!("locks/{}.sqlite", r.id));
    if fs::symlink_metadata(&path).is_err() {
        return false;
    }
    let db = Connection::open(&path).unwrap();
    db.busy_timeout(Duration::ZERO).unwrap();
    db.execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE")
        .is_err()
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn timed(r: &Repo, args: &[&str], code: i32) -> (Output, Duration) {
    let began = Instant::now();
    let out = r.run(args, code);
    (out, began.elapsed())
}

#[test]
fn a_native_root_holds_its_lock_from_start_through_stop() {
    let r = Repo::new();
    assert!(!held(&r));
    r.run(&["start"], 0);
    until("held once registered", || held(&r));
    let s = r.layout().unwrap();
    // On Linux the CLI's evidence is the holder pid: the clone daemon's own,
    // visible in this pid namespace, not the no-inspection (Darwin) branch,
    // where `file_key` and `locks` are `None` and the settled row decides.
    #[cfg(target_os = "linux")]
    {
        let end = Instant::now() + Duration::from_secs(5);
        let owner = socket::ping(&s, end).unwrap();
        let stats = socket::call(&s, &owner, &Request::Stats, end)
            .unwrap()
            .unwrap();
        let pid = stats["pid"].as_i64().unwrap() as f64;
        let source = squeal_ps::host_source().unwrap();
        let key = source
            .file_key(&r.dir.join(format!("locks/{}.sqlite", r.id)))
            .unwrap();
        let holders: Vec<f64> = source
            .locks()
            .unwrap()
            .into_iter()
            .filter(|l| l.file == key && !l.blocked)
            .filter_map(|l| l.pid)
            .collect();
        assert!(
            !holders.is_empty() && holders.iter().all(|&p| p == pid),
            "{holders:?} {pid}"
        );
    }
    for round in 0..2 {
        // A repeated start joins its own holder instead of waiting 30 s on it.
        let (out, took) = timed(&r, &["start"], 0);
        assert!(took < Duration::from_secs(10), "{round} {took:?}");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            text.starts_with("Squeal daemon alive for"),
            "{round} {text}"
        );
        assert!(held(&r));
        let (_, took) = timed(&r, &["stop"], 0);
        assert!(took < Duration::from_secs(10), "{round} {took:?}");
        assert!(!held(&r), "{round}: free once stop returns");
        assert!(r.mark().exists());
        r.run(&["start"], 0);
        until("held again", || held(&r));
    }
    // Service teardown: every root has released before Shutdown answers.
    let end = Instant::now() + Duration::from_secs(30);
    let owner = socket::ping(&s, end).unwrap();
    let reply = socket::call(&s, &owner, &Request::Shutdown, end)
        .unwrap()
        .unwrap();
    assert_eq!(reply["drained"].as_bool(), Some(true), "{reply:?}");
    assert!(!held(&r), "released before the drained reply");
}

#[test]
fn a_sibling_registration_is_no_evidence_for_a_foreign_holder() {
    let r = Repo::new();
    r.git(&["add", "."]);
    r.git(&[
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@example.com",
        "commit",
        "-qm",
        "init",
    ]);
    r.git(&["worktree", "add", "--detach", "-q", "../sibling", "HEAD"]);
    r.run(&["start", "../sibling"], 0);
    // A legacy holder of this root's lock, with no socket: as before 436,
    // stop waits its 30 s for it even though the clone daemon answers.
    fs::create_dir_all(r.dir.join("locks")).unwrap();
    let lock = Connection::open(r.dir.join(format!("locks/{}.sqlite", r.id))).unwrap();
    lock.execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE")
        .unwrap();
    let (out, took) = timed(&r, &["stop"], 1);
    assert!(took >= Duration::from_secs(29), "{took:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("still holds its lock"),
        "{out:?}"
    );
    drop(lock);
    r.run(&["stop", "../sibling"], 0);
}
