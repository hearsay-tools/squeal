//! 032-393 (032 D15, decision 22294; reproduces 032-379): an already-open
//! Claude Code session hears a stop that follows its SessionStart within the
//! 10 s told-start grace. The spawned daemon's committed registration ends
//! the grace, as 0.1.812's first heartbeat at registration did. No hook runs
//! between SessionStart and the stop. Red before 393: the first prompt is
//! silent, or says "A daemon is starting" beside an owed failure.
//! Evidence: `research/beta-5-r6-stop-warning.md`,
//! `research/beta-5-r6-start-evidence.md`.
use super::{
    FAILING, ORIGINAL, Repo, claude, db, register, repo, results, stop, text, until, worktree,
};
use rusqlite::OptionalExtension;
use squeal_json::{Value, object, parse};
use std::time::{SystemTime, UNIX_EPOCH};

/// The prompt must come this soon after the told start to fall inside the
/// 10 s grace with margin; slower setups cannot discriminate and fail here.
const MARGIN_MS: i64 = 8_000;

fn wall() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

fn meta(repo: &Repo, key: &str) -> Option<String> {
    db(repo)
        .query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
        .optional()
        .unwrap()
}

/// The session's liveness slot (one consumer in this worktree).
fn slot(repo: &Repo) -> Value {
    let raw = meta(repo, &format!("liveness-told:{}", worktree(repo))).unwrap_or_default();
    let Ok(Value::Object(all)) = parse(&raw) else {
        panic!("liveness slot {raw:?}")
    };
    assert_eq!(all.len(), 1, "{raw}");
    all.iter().next().unwrap().1.clone()
}

fn prompt(repo: &Repo) -> String {
    text(&claude(
        repo,
        "user-prompt-submit",
        "UserPromptSubmit",
        object! {},
    ))
}

/// SessionStart, an optional wait for the owed failure, the stop, and the
/// first prompt inside the grace. Returns that prompt's output.
fn case(repo: &Repo, args: &[&str], owed: bool) -> String {
    let entered = wall();
    register(repo);
    let start = slot(repo)["startingSince"]
        .as_i64()
        .unwrap_or_else(|| panic!("no told start: {:?}", slot(repo)));
    // Before 393 there is no row; the timing is printed either way.
    let serving = meta(repo, &format!("dev.ledger.{}.serving", worktree(repo)));
    eprintln!(
        "393 timing: hook entered {entered}, startingSince {start} (+{}), serving {serving:?}",
        start - entered
    );
    assert!(start >= entered, "the told start is this SessionStart's");
    if let Some(at) = serving.as_deref().map(|s| s.parse::<i64>().unwrap()) {
        assert!(
            at >= start,
            "registration {at} before the told start {start}"
        );
    }
    if owed {
        until("owed failure", repo, || {
            results(repo, "x.test.mjs").iter().any(|r| r.2 == "fail")
        });
    }
    stop(repo, args);
    let out = prompt(repo);
    let age = wall() - start;
    eprintln!(
        "393 first prompt at +{age} ms: {out:?}; slot {:?}",
        slot(repo)
    );
    assert!(age < MARGIN_MS, "too slow to test the grace: {age} ms");
    assert!(!out.contains("A daemon is starting"), "{out}");
    let told = slot(repo);
    assert_eq!(
        told["state"].as_str(),
        Some("stopped by request"),
        "{told:?}"
    );
    out
}

/// Told once: the next prompt and a Stop say nothing new.
fn quiet_after(repo: &Repo) {
    assert_eq!(prompt(repo), "", "the second prompt");
    let out = claude(repo, "stop", "Stop", object! {"stop_hook_active" => false});
    assert!(!text(&out).contains("stopped"), "{out:?}");
}

#[test]
fn a_held_stop_inside_the_grace_is_told_at_the_first_prompt() {
    let repo = repo(None, ORIGINAL);
    let out = case(&repo, &["--until-start"], false);
    assert!(
        out.contains("SQUEAL · the daemon is stopped until `squeal start` at revision"),
        "{out}"
    );
    quiet_after(&repo);
}

#[test]
fn an_ordinary_stop_inside_the_grace_is_told_at_the_first_prompt() {
    let repo = repo(None, ORIGINAL);
    let out = case(&repo, &[], false);
    assert!(
        out.contains("SQUEAL · the daemon is stopped by request at revision"),
        "{out}"
    );
    quiet_after(&repo);
}

/// The failure owed from the first scan comes with the held stop, once.
#[test]
fn an_owed_failure_inside_the_grace_comes_with_the_held_stop() {
    let repo = repo(Some("lookup-then-run-missing"), FAILING);
    let out = case(&repo, &["--until-start"], true);
    assert!(out.contains("intentional"), "{out}");
    assert!(
        out.contains("The daemon is stopped until `squeal start` (`squeal stop --until-start`); no edit or Git operation starts one"),
        "{out}"
    );
    assert_eq!(out.matches("intentional").count(), 1, "{out}");
    let again = prompt(&repo);
    assert!(!again.contains("intentional"), "{again}");
    quiet_after(&repo);
}
