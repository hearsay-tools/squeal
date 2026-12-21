//! Stops during a held walk, and the owner that replaces the stopped one.
use super::*;

/// True once `squeal stop` has begun retiring this worktree: its root is no
/// longer `active` in the daemon's stats, or the daemon itself is stopping.
fn retiring(repo: &Repo) -> bool {
    let Ok(layout) = Scratch::open_live_in(&repo.root, Some(repo.runtime.clone())) else {
        return true;
    };
    let end = Instant::now() + Duration::from_secs(2);
    let Ok(owner) = socket::ping(&layout, end) else {
        return true;
    };
    if owner.lifecycle != Lifecycle::Ready {
        return true;
    }
    let Ok(Ok(stats)) = socket::call(&layout, &owner, &Request::Stats, end) else {
        return true;
    };
    let id = squeal_store::layout::worktree_id_for(&repo.root).unwrap();
    !stats["roots"].as_array().is_some_and(|roots| {
        roots
            .iter()
            .any(|r| r["worktree"] == id.as_str() && r["phase"] == "active")
    })
}

/// The 431 contract for a stop during a held walk, with `client` (a named
/// wait, or a run whose reach-now job still waits on the walk) given up
/// first. Retirement begins while the provider gate is still closed; once
/// the gate opens the stop ends promptly, and a replacement owner starts
/// dormant with no dispatch or run left over from the stopped one.
///
/// The provider connect itself is not cancelled by exit: before the gate
/// opens, stop waits for it (red at ed65aedb04; transport, 437).
fn stop_during_a_held_walk(client: &[&str]) {
    let (repo, gate, _linked) = dormant();
    let asked = bounded(&repo, client, Duration::from_secs(10));
    held(&repo);
    assert_eq!(asked.code, Some(3), "{}", asked.stderr);
    let mut stop = repo
        .cli()
        .arg("stop")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let by = Instant::now() + Duration::from_secs(10);
    while !retiring(&repo) {
        assert!(Instant::now() < by, "stop never began retiring the owner");
        assert!(stop.try_wait().unwrap().is_none(), "stop ended at once");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!repo.runtime.join("go").exists());
    gate.open();
    let opened = Instant::now();
    let code = loop {
        if let Some(status) = stop.try_wait().unwrap() {
            break status.code();
        }
        if opened.elapsed() > Duration::from_secs(15) {
            let _ = stop.kill();
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let out = stop.wait_with_output().unwrap();
    eprintln!(
        "{client:?} then stop: code {code:?}, {:?} after the gate opened\n{}",
        opened.elapsed(),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(code, Some(0), "stop did not end once the provider answered");

    let dispatched = fs::read_to_string(repo.runtime.join("ssh.log")).unwrap();
    let started = bounded(&repo, &["start"], Duration::from_secs(20));
    assert_eq!(started.code, Some(0), "{}", started.stderr);
    owner_status(&repo, &repo.root, Duration::from_secs(5)).unwrap();
    std::thread::sleep(Duration::from_millis(1000));
    let snap = bounded(&repo, &["status", "--json"], Duration::from_secs(5));
    assert_eq!(json(&snap)["remoteState"], "dormant", "{}", snap.stdout);
    let after = fs::read_to_string(repo.runtime.join("ssh.log")).unwrap();
    assert_eq!(
        after, dispatched,
        "the stopped owner's walk dispatched again"
    );
    assert_eq!(runs(&repo), 0, "a run was left over from the stopped owner");
}

#[test]
fn a_stop_during_a_held_walk_ends_and_a_new_owner_answers() {
    stop_during_a_held_walk(&["status", "--json", "--wait=1500", "x.test.mjs"])
}

#[test]
fn a_stop_with_a_waiting_run_job_ends_and_a_new_owner_answers() {
    stop_during_a_held_walk(&["run", "tests", "x.test.mjs", "--wait", "1500"])
}
