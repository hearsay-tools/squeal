//! #394, 026 D21.4: a run that no pool took starts by itself once one is free,
//! also under `lookup-only`, where nothing else asks for the files.
use super::*;

fn text(r: &Ran) -> String {
    format!("{}{}", r.stdout, r.stderr)
}
/// The number of runs, once it is not zero any more.
fn started(repo: &Repo, within: Duration) -> i64 {
    let by = Instant::now() + within;
    loop {
        match runs(repo) {
            0 if Instant::now() < by => std::thread::sleep(Duration::from_millis(100)),
            n => return n,
        }
    }
}
fn passed(repo: &Repo) {
    let args = ["status", "--json", "--wait=20000", "x.test.mjs"];
    let pass = bounded(repo, &args, Duration::from_secs(25));
    assert_eq!(pass.code, Some(0), "{}", text(&pass));
    assert_eq!(json(&pass)["selection"]["result"], "pass");
}

/// The client is gone before the walk ends, so nobody asks again.
fn asked_during_a_walk(when_full: &str, client: &[&str], runs_then: bool) {
    let (repo, gate, _path) = start_with(when_full);
    let asked = bounded(&repo, client, Duration::from_secs(10));
    held(&repo);
    let said = text(&asked);
    assert_eq!(asked.code, Some(3), "{said}");
    assert!(asked.took < Duration::from_secs(5), "{:?}", asked.took);
    assert_eq!(runs(&repo), 0, "a run started before the walk bound");
    gate.open();
    let limit = if runs_then { 25 } else { 5 };
    let n = started(&repo, Duration::from_secs(limit));
    assert_eq!(n > 0, runs_then, "{when_full} {client:?}: {n} runs");
    let kept = said.contains("; the request runs once a lease is claimed");
    assert_eq!(kept, runs_then, "{client:?}: {said}");
    if runs_then {
        passed(&repo);
        assert_eq!(runs(&repo), 1, "{when_full} {client:?}: taken twice");
    }
}

#[test]
fn a_full_run_whose_client_left_during_the_walk_starts_at_the_bind() {
    asked_during_a_walk("wait", &["run", "--all", "--wait", "1500"], true);
    asked_during_a_walk("not-run", &["run", "--all", "--wait", "1500"], true);
}
#[test]
fn a_forced_and_a_group_run_start_at_the_bind() {
    asked_during_a_walk("wait", &["run", "--all", "--force", "--wait", "1500"], true);
    asked_during_a_walk("wait", &["run", "tests", "--wait", "1500"], true);
}
/// Its files need a listing, which its client can no longer read.
#[test]
fn a_narrow_run_says_nothing_of_a_later_start() {
    asked_during_a_walk(
        "wait",
        &["run", "tests", "x.test.mjs", "--wait", "1500"],
        false,
    );
}

/// Two clients of one selection, the first gone before the pool is bound and
/// the second waiting for it: one run, whichever of the two asked first.
fn asked_twice(left: &[&str], waits: &[&str], left_first: bool) {
    let (repo, gate, _path) = start_with("wait");
    let case = format!("{left:?} {waits:?} {left_first}");
    let leave = || {
        let gone = bounded(&repo, left, Duration::from_secs(10));
        let said = text(&gone);
        assert!(
            said.contains("; the request runs once a lease is claimed"),
            "{case}: {said}"
        );
    };
    std::thread::scope(|s| {
        let client = || {
            let client = s.spawn(|| bounded(&repo, waits, Duration::from_secs(30)));
            held(&repo);
            std::thread::sleep(Duration::from_millis(700));
            client
        };
        let client = if left_first {
            leave();
            client()
        } else {
            let client = client();
            leave();
            client
        };
        assert_eq!(runs(&repo), 0, "{case}");
        gate.open();
        let answer = client.join().unwrap();
        assert_eq!(answer.code, Some(0), "{case}: {}", text(&answer));
    });
    // The forgotten one would start behind the client's own.
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(runs(&repo), 1, "{case}");
}
const LEAVES: [&str; 2] = ["--wait", "1500"];
const STAYS: [&str; 2] = ["--wait", "20000"];

#[test]
fn a_forced_client_settles_the_kept_full_run() {
    for left_first in [true, false] {
        let left = [&["run", "--all"], &LEAVES[..]].concat();
        let waits = [&["run", "--all", "--force"], &STAYS[..]].concat();
        asked_twice(&left, &waits, left_first);
    }
}
#[test]
fn a_client_settles_the_kept_forced_run() {
    for left_first in [true, false] {
        let left = [&["run", "--all", "--force"], &LEAVES[..]].concat();
        let waits = [&["run", "--all"], &STAYS[..]].concat();
        asked_twice(&left, &waits, left_first);
    }
}
#[test]
fn a_client_settles_a_kept_run_of_its_own_lane_or_group() {
    for left_first in [true, false] {
        let left = [&["run", "--fast"], &LEAVES[..]].concat();
        let waits = [&["run", "--fast", "--force"], &STAYS[..]].concat();
        asked_twice(&left, &waits, left_first);
        let left = [&["run", "tests"], &LEAVES[..]].concat();
        let waits = [&["run", "tests"], &STAYS[..]].concat();
        asked_twice(&left, &waits, left_first);
    }
}
/// One that was killed never asks, so the kept run waits for it only briefly.
#[test]
fn a_kept_run_does_not_wait_for_a_client_that_was_killed() {
    let (repo, gate, _path) = start_with("wait");
    let all = [&["run", "--all"], &STAYS[..]].concat();
    let killed = bounded(&repo, &all, Duration::from_secs(2));
    assert_eq!(killed.code, None, "{}", text(&killed));
    let all = [&["run", "--all"], &LEAVES[..]].concat();
    let left = bounded(&repo, &all, Duration::from_secs(10));
    assert_eq!(left.code, Some(3), "{}", text(&left));
    gate.open();
    assert_eq!(started(&repo, Duration::from_secs(40)), 1);
}
/// Every result is current, so only a forced run starts one.
#[test]
fn a_later_request_without_force_keeps_the_force() {
    for client_waits in [true, false] {
        let (repo, gate, path) = start_with("wait");
        gate.open();
        let first = bounded(
            &repo,
            &[&["run", "--all"], &STAYS[..]].concat(),
            Duration::from_secs(25),
        );
        assert_eq!(first.code, Some(0), "{}", text(&first));
        assert_eq!(runs(&repo), 1);
        let stopped = repo.cli().arg("stop").output().unwrap();
        assert!(stopped.status.success(), "{stopped:?}");
        fs::remove_file(repo.runtime.join("go")).unwrap();
        fs::remove_file(repo.runtime.join("ssh.log")).unwrap();
        let started = repo.cli().env("PATH", &path).arg("start").output().unwrap();
        assert!(started.status.success(), "{started:?}");

        let forced = [&["run", "--all", "--force"], &LEAVES[..]].concat();
        let left = bounded(&repo, &forced, Duration::from_secs(10));
        assert_eq!(left.code, Some(3), "{}", text(&left));
        held(&repo);
        std::thread::scope(|s| {
            let wait = if client_waits { STAYS } else { LEAVES };
            let plain = [&["run", "--all"], &wait[..]].concat();
            let repo = &repo;
            let client = s.spawn(move || bounded(repo, &plain, Duration::from_secs(25)));
            if client_waits {
                std::thread::sleep(Duration::from_millis(700));
                gate.open();
            }
            let answer = client.join().unwrap();
            let code = if client_waits { 0 } else { 3 };
            assert_eq!(answer.code, Some(code), "{}", text(&answer));
            gate.open();
        });
        let by = Instant::now() + Duration::from_secs(25);
        while runs(&repo) < 2 && Instant::now() < by {
            std::thread::sleep(Duration::from_millis(100));
        }
        std::thread::sleep(Duration::from_secs(3));
        assert_eq!(runs(&repo), 2, "client waits: {client_waits}");
    }
}

/// The machine refuses, and comes back. The pool rests for a minute first.
#[test]
fn a_full_run_that_no_pool_took_starts_when_the_machine_is_back() {
    let (repo, gate, _path) = start_with("wait");
    let refuse = repo.runtime.join("refuse");
    fs::write(
        &refuse,
        "ssh: connect to host one port 22: Connection refused",
    )
    .unwrap();
    gate.open();
    let mut answers = vec![];
    for _ in 0..2 {
        let args = ["run", "--all", "--wait", "20000"];
        let asked = bounded(&repo, &args, Duration::from_secs(25));
        let said = text(&asked);
        assert_eq!(asked.code, Some(3), "{said}");
        assert!(said.contains("box unreachable ("), "{said}");
        answers.push(said);
    }
    let status = bounded(&repo, &["status"], Duration::from_secs(5)).stdout;
    assert!(
        status.contains("; Squeal looks again by itself"),
        "{status}"
    );
    fs::remove_file(&refuse).unwrap();
    assert!(started(&repo, Duration::from_secs(90)) > 0, "forgotten");
    for said in answers {
        assert!(
            said.contains("; the request runs once a lease is claimed"),
            "{said}"
        );
    }
    passed(&repo);
    assert_eq!(runs(&repo), 1);
}

/// With `whenFull: "not-run"` a walk that found nothing ends the request.
#[test]
fn a_full_run_is_not_kept_where_no_pool_is_waited_for() {
    let (repo, gate, _path) = start_with("not-run");
    fs::write(repo.runtime.join("refuse"), "ssh: refused").unwrap();
    gate.open();
    let args = ["run", "--all", "--wait", "20000"];
    let asked = bounded(&repo, &args, Duration::from_secs(25));
    let said = text(&asked);
    assert_eq!(asked.code, Some(3), "{said}");
    assert!(said.contains("not run until the next code edit"), "{said}");
    assert!(!said.contains("the request runs"), "{said}");
}

/// 032-1098: the oldest owner sleeps with no queued files, but it has promised
/// a run. Under pressure it declines and the next resting owner yields instead.
#[cfg(target_os = "linux")]
#[test]
fn a_kept_request_keeps_its_place_but_not_the_next_one() {
    if std::env::var_os("GITHUB_ACTIONS").is_none() {
        return;
    }
    let (repo, gate, _) = start_with("wait");
    let refuse = repo.runtime.join("refuse");
    fs::write(
        &refuse,
        "ssh: connect to host one port 22: Connection refused",
    )
    .unwrap();
    gate.open();
    let asked = bounded(
        &repo,
        &["run", "--all", "--wait", "20000"],
        Duration::from_secs(25),
    );
    let said = text(&asked);
    assert!(
        said.contains("; the request runs once a lease is claimed"),
        "{said}"
    );
    let (layout, owner) = repo.ready();
    let roots = || {
        super::super::call(&layout, &owner, Request::Stats)["roots"]
            .as_array()
            .unwrap()
            .to_vec()
    };
    let original = roots()[0]["registration"].clone();
    let local = repo.runtime.join("local");
    fs::create_dir(&local).unwrap();
    std::thread::sleep(Duration::from_secs(1));
    for i in 2..=33 {
        let root = repo.runtime.join(i.to_string());
        let added = repo
            .command("git")
            .args(["worktree", "add", "--detach", "-q"])
            .arg(&root)
            .status()
            .unwrap();
        assert!(added.success());
        fs::create_dir(root.join("node_modules")).unwrap();
        let config = root.join("squeal.config.json");
        let policy = fs::read_to_string(&config).unwrap().replacen(
            '{',
            r#"{"remote":{"allowed":false},"#,
            1,
        );
        fs::write(config, policy).unwrap();
        if i == 33 {
            std::thread::sleep(Duration::from_secs(3));
            for r in roots() {
                let obs = &r["observation"];
                println!(
                    "{}: ready {}, hosts {}, running {}, quiet {}, problem {}",
                    r["registration"].as_str().unwrap_or("starting"),
                    to_string(&obs["ready"]),
                    to_string(&obs["hosts"]),
                    to_string(&obs["running"]),
                    to_string(&obs["quiet"]),
                    to_string(&obs["problem"])
                );
            }
        }
        // Siblings use a home without a pool. Only the original can start the run.
        let join = repo
            .cli()
            .env("HOME", &local)
            .arg("daemon")
            .arg(&root)
            .output()
            .unwrap();
        assert!(join.status.success(), "worktree {i}: {join:?}");
    }
    let active = roots();
    assert_eq!(active.len(), 32);
    assert!(
        active.iter().any(|r| r["registration"] == original),
        "worktree 33 displaced the owner of the promised run"
    );
    assert_eq!(runs(&repo), 0);
    fs::remove_file(refuse).unwrap();
    assert_eq!(started(&repo, Duration::from_secs(90)), 1, "forgotten");
    passed(&repo);
    repo.shutdown();
}
