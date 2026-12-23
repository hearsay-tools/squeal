//! Named waits and runs during a held walk, and the walk's later success.
use super::*;

/// `client` wakes the stack and is held at the gate. It must end by its own
/// deadline with no verdict, and then, gate still closed, the owner and its
/// sibling must both answer. After the gate opens the named wait resumes to
/// a pass with the inventory listed, from one run that is not replayed.
fn held_request(client: &[&str], code: i32) {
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
    held_request(&["status", "--json", "--wait=1500", "x.test.mjs"], 3)
}

#[test]
fn a_manual_run_during_a_held_walk_leaves_the_owner_answering() {
    held_request(&["run", "tests", "x.test.mjs", "--wait", "1500"], 3)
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

/// Initial resume on a listed worktree: a second owner holds a walk started
/// by an edit, a named wait gives up during it, and once the walk binds the
/// owner runs the edited file with no client traffic, exactly once.
#[test]
fn a_bound_walk_runs_the_owed_file_without_client_traffic() {
    let (repo, gate, path) = start();
    gate.open();
    let first = bounded(
        &repo,
        &["run", "tests", "x.test.mjs", "--wait", "20000"],
        Duration::from_secs(25),
    );
    assert_eq!(first.code, Some(0), "{} {}", first.stdout, first.stderr);
    assert_eq!(runs(&repo), 1);
    let stop = bounded(&repo, &["stop"], Duration::from_secs(20));
    assert_eq!(stop.code, Some(0), "{}", stop.stderr);
    fs::remove_file(repo.runtime.join("go")).unwrap();
    fs::remove_file(repo.runtime.join("ssh.log")).unwrap();
    let started = repo.cli().env("PATH", &path).arg("start").output().unwrap();
    assert!(started.status.success(), "{started:?}");
    owner_status(&repo, &repo.root, Duration::from_secs(5)).unwrap();

    fs::write(
        repo.root.join("x.test.mjs"),
        "import test from 'node:test'; test('edited',()=>{});",
    )
    .unwrap();
    held(&repo);
    let asked = bounded(
        &repo,
        &["status", "--json", "--wait=1500", "x.test.mjs"],
        Duration::from_secs(10),
    );
    eprintln!(
        "owed wait: code {:?} after {:?}\n{}",
        asked.code, asked.took, asked.stderr
    );
    assert_eq!(asked.code, Some(3), "{} {}", asked.stdout, asked.stderr);
    owner_status(&repo, &repo.root, Duration::from_secs(3)).unwrap();
    assert_eq!(runs(&repo), 1, "a run started before the walk bound");

    gate.open();
    let by = Instant::now() + Duration::from_secs(15);
    while runs(&repo) == 1 {
        assert!(
            Instant::now() < by,
            "the bound owner never ran the edited file"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let pass = bounded(
        &repo,
        &["status", "--json", "--wait=20000", "x.test.mjs"],
        Duration::from_secs(25),
    );
    assert_eq!(pass.code, Some(0), "{} {}", pass.stdout, pass.stderr);
    assert_eq!(json(&pass)["selection"]["result"], "pass");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(runs(&repo), 2, "the owed request ran twice");
}
