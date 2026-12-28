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
