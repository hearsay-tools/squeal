//! 032-394 windows: work queued before dispatch, a second interruption
//! after the restart's first inventory, the restart's full key withdrawal
//! (control for 401) and a queued row at a withdrawn key.
use super::super::{
    ORIGINAL, Repo, claude, db, git, register, repo, results, runs, saved, status, stop, until,
    worktree,
};
use super::{SLOW_FAILING, evidence, failed, row, running, start, wait_failed};
use rusqlite::OptionalExtension;
use squeal_json::{object, to_string};
use std::{
    thread,
    time::{Duration, Instant},
};

const OTHER: &str = "import test from 'node:test'; test('other',()=>{});";
const OTHER_SLOW_FAILING: &str = "import test from 'node:test';
test('other edit', async () => {
  await new Promise((r) => setTimeout(r, 3000));
  throw Error('intentional');
});";

/// What readers make of the durable rows while stopped (mixed readers at a
/// withdrawn key: `(NULL, queued)`). Evidence only, printed for 401.
fn readers(repo: &Repo, label: &str) {
    let plain = repo.cli().arg("status").output().unwrap();
    let stop_hook = claude(repo, "stop", "Stop", object! {"stop_hook_active" => false});
    eprintln!(
        "394 readers {label}: rows x {:?} w {:?}; status --json {}; status {}; Stop hook {}",
        row(repo, "x.test.mjs"),
        row(repo, "other/w.test.mjs"),
        to_string(&status(repo)),
        String::from_utf8_lossy(&plain.stdout),
        String::from_utf8_lossy(&stop_hook.stdout)
    );
}

/// Work queued behind a running tier never passes through running cleanup.
/// Two projects run serially in one lane: x (app) and w (other) change in
/// one batch, x runs and w waits in the scheduler, in memory only.
#[test]
fn work_queued_before_dispatch_is_handed_to_the_explicit_start() {
    let repo = repo(None, ORIGINAL);
    std::fs::create_dir(repo.root.join("other")).unwrap();
    std::fs::write(repo.root.join("other/w.test.mjs"), OTHER).unwrap();
    std::fs::write(
        repo.root.join("squeal.config.json"),
        r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]},{"name":"other","include":["other/**/*.test.mjs"]}],"coverage":{"enabled":false}}"#,
    )
    .unwrap();
    git(&repo, &["add", "."]);
    register(&repo);
    saved(&repo);
    let w = "other/w.test.mjs";
    until("w listed", &repo, || {
        row(&repo, w).is_some_and(|r| r.0.is_some())
    });
    let w_before = row(&repo, w).unwrap();
    // One batch edits both files.
    claude(&repo, "user-prompt-submit", "UserPromptSubmit", object! {});
    std::fs::write(repo.root.join(w), OTHER_SLOW_FAILING).unwrap();
    std::fs::write(repo.root.join("x.test.mjs"), SLOW_FAILING).unwrap();
    let batch = object! {"tool_calls" => vec![object! {"tool_name" => "Edit"}]};
    let mut w_seen = vec![];
    until("x running, w keyed", &repo, || {
        claude(&repo, "post-tool-batch", "PostToolBatch", batch.clone());
        let r = row(&repo, w).unwrap();
        if w_seen.last() != Some(&r) {
            w_seen.push(r.clone());
        }
        row(&repo, "x.test.mjs").is_some_and(|r| r.1.as_deref() == Some("running"))
            && r.0.is_some()
            && r.0 != w_before.0
    });
    thread::sleep(Duration::from_millis(300));
    let w_queued = row(&repo, w).unwrap();
    w_seen.push(w_queued.clone());
    eprintln!(
        "394 before stop: w rows {w_seen:?}, x {:?}",
        row(&repo, "x.test.mjs")
    );
    // Never claimed: w was not dispatched beside x, and x is not done.
    assert!(
        w_seen.iter().all(|r| r.1.is_none()),
        "{w_seen:?}; {}",
        evidence(&repo)
    );
    assert_eq!(failed(&repo), 0, "{}", evidence(&repo));
    stop(&repo, &["--until-start"]);
    let at_stop = (row(&repo, "x.test.mjs"), row(&repo, w));
    readers(&repo, "queued before dispatch, held stop");
    assert_eq!(
        at_stop.1,
        Some((w_queued.0.clone(), Some("queued".into()))),
        "{at_stop:?}; {}",
        evidence(&repo)
    );
    assert_eq!(
        at_stop.0.as_ref().and_then(|r| r.1.as_deref()),
        Some("queued"),
        "{at_stop:?}; {}",
        evidence(&repo)
    );
    start(&repo);
    let by = Instant::now() + Duration::from_secs(60);
    let w_failed = |repo: &Repo| {
        results(repo, w)
            .iter()
            .filter(|r| r.0 == "other edit" && r.2 == "fail")
            .count()
    };
    while (failed(&repo) == 0 || w_failed(&repo) == 0) && Instant::now() < by {
        thread::sleep(Duration::from_millis(100));
    }
    thread::sleep(Duration::from_secs(2));
    let after = evidence(&repo);
    eprintln!("394 queued before dispatch: at stop {at_stop:?}; after {after}");
    assert_eq!((w_failed(&repo), failed(&repo)), (1, 1), "{after}");
    assert!(runs(&repo, "y.test.mjs").is_empty(), "{after}");
}

/// Rows from `squeal start` until x is claimed again, sampled about every
/// millisecond on one read connection (sampling: a shorter state can hide).
fn rows_until_claimed(repo: &Repo) -> Vec<Option<(Option<String>, Option<String>)>> {
    let db = db(repo);
    let mut q = db
        .prepare(
            "SELECT key, pending FROM test_file_keys WHERE worktree_id=?1 AND path='x.test.mjs'",
        )
        .unwrap();
    let id = worktree(repo);
    let by = Instant::now() + Duration::from_secs(60);
    let mut seen = vec![];
    loop {
        let r = q
            .query_row([&id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
            .unwrap();
        if seen.last() != Some(&r) {
            seen.push(r.clone());
        }
        if r.is_some_and(|r: (Option<String>, Option<String>)| r.1.as_deref() == Some("running")) {
            return seen;
        }
        assert!(
            Instant::now() < by,
            "never claimed: {seen:?}; {}",
            evidence(repo)
        );
        thread::sleep(Duration::from_millis(1));
    }
}

/// A second stop after the restart's first inventory commit, before the
/// owed run completes. Once the inventory proves the key again, no
/// same-key NULL window opens before the claim.
#[test]
fn a_second_interruption_after_restart_keeps_the_debt() {
    let repo = repo(None, ORIGINAL);
    register(&repo);
    saved(&repo);
    let key = running(&repo);
    stop(&repo, &["--until-start"]);
    start(&repo);
    let seen = rows_until_claimed(&repo);
    eprintln!("394 rows from start to claim: {seen:?}");
    // From the first row the inventory keyed after any withdrawal.
    let keyed =
        |r: &Option<(Option<String>, Option<String>)>| r.as_ref().is_some_and(|r| r.0.is_some());
    let withdrawn = seen.iter().position(|r| !keyed(r)).unwrap_or(0);
    let proven = withdrawn + seen[withdrawn..].iter().position(keyed).unwrap();
    assert!(
        seen[proven..].iter().all(|r| r
            .as_ref()
            .is_some_and(|r| r.0.as_deref() == Some(key.as_str()) && r.1.is_some())),
        "a same-key NULL window after the inventory: {seen:?}; {}",
        evidence(&repo)
    );
    stop(&repo, &[]);
    assert_eq!(
        row(&repo, "x.test.mjs"),
        Some((Some(key.clone()), Some("queued".into()))),
        "{}",
        evidence(&repo)
    );
    assert_eq!(failed(&repo), 0, "{}", evidence(&repo));
    start(&repo);
    wait_failed(&repo, 1);
    thread::sleep(Duration::from_secs(2));
    let after = evidence(&repo);
    assert_eq!(failed(&repo), 1, "{after}");
    assert_eq!(row(&repo, "x.test.mjs"), Some((Some(key), None)), "{after}");
    assert!(runs(&repo, "y.test.mjs").is_empty(), "{after}");
}

/// Control for 401, not a 394 guarantee: a restart's first revision
/// withdraws every key of the worktree before its first inventory commit
/// (gate: `journal/batch.rs` `Write::Revision` with `revoke` and no narrow
/// withdrawal calls `results::invalidate(tx, id, None)`, whose `KEYS`
/// statement sets `key=NULL, pending=NULL`). The owed row passes through
/// `(NULL, NULL)` with no edit at all. The debt survives in the engine
/// only; a stop inside the window marks `(NULL, queued)`.
#[test]
fn a_restart_withdraws_the_owed_key_before_its_first_inventory() {
    let repo = repo(None, ORIGINAL);
    register(&repo);
    saved(&repo);
    let key = running(&repo);
    stop(&repo, &["--until-start"]);
    start(&repo);
    let seen = rows_until_claimed(&repo);
    eprintln!("394 withdrawal gap: {seen:?}");
    assert_eq!(seen[0], Some((Some(key.clone()), Some("queued".into()))));
    assert!(seen.contains(&Some((None, None))), "{seen:?}");
    wait_failed(&repo, 1);
    assert_eq!(failed(&repo), 1, "{}", evidence(&repo));
}

/// A stop inside a withdrawal window leaves `(NULL, queued)`: the queue
/// intent without a key. The test writes that row into the stopped store
/// (the timing window is too short to hit on demand). Readers are printed
/// for 401; one start runs the file once at the key its inventory proves.
#[test]
fn a_queued_row_at_a_withdrawn_key_runs_once_after_start() {
    let repo = repo(None, ORIGINAL);
    register(&repo);
    saved(&repo);
    let key = running(&repo);
    stop(&repo, &["--until-start"]);
    assert_eq!(
        row(&repo, "x.test.mjs"),
        Some((Some(key.clone()), Some("queued".into())))
    );
    db(&repo)
        .execute(
            "UPDATE test_file_keys SET key=NULL WHERE worktree_id=?1 AND path='x.test.mjs'",
            [worktree(&repo)],
        )
        .unwrap();
    readers(&repo, "(NULL, queued), held stop");
    assert_eq!(
        row(&repo, "x.test.mjs"),
        Some((None, Some("queued".into())))
    );
    assert_eq!(failed(&repo), 0, "{}", evidence(&repo));
    start(&repo);
    wait_failed(&repo, 1);
    thread::sleep(Duration::from_secs(2));
    let after = evidence(&repo);
    assert_eq!(failed(&repo), 1, "{after}");
    assert_eq!(row(&repo, "x.test.mjs"), Some((Some(key), None)), "{after}");
    assert!(runs(&repo, "y.test.mjs").is_empty(), "{after}");
}
