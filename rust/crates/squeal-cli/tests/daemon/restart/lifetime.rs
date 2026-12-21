//! 032-383 (decision 20370; 011 C9 and 032 D15 as amended 2026-12-21): a
//! stopped worktree's hooks may start a history-only clone. With no sibling,
//! it exits one 60 s idle period after its last use, never 60 + 60. It
//! validates nothing. News it could not deliver stays owed across the exit;
//! news a host accepted is not told again by the next process.
//!
//! The two cold cases of `58c2270ad9` (a held stop and an unchanged ordinary
//! stop), without its obsolete no-process assertion. They run side by side
//! so one real expiry covers both. The exit is read from `/proc` only: no
//! socket call follows the last hook, so nothing but the clone's own clock
//! decides when it leaves.
//!
//! Run on Linux, from `rust/`, about 80 s:
//! `cargo test --locked -p squeal-cli --test cli -- daemon::restart::lifetime --nocapture`
use super::{
    FAILING, ORIGINAL, Repo, claude, edit, register, repo, results, revisions, runs, saved, stop,
    text, until, worktree,
};
use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Request},
};
use squeal_json::{Value, object, to_string};
use std::{
    fs,
    io::Write,
    process::Stdio,
    thread,
    time::{Duration, Instant},
};

/// One idle period, from the last use, with the reaper's tick and drain.
const IDLE: Duration = Duration::from_secs(60);
const SLACK: Duration = Duration::from_secs(15);

/// The clone process serving this repository's clone, found in `/proc`:
/// (pid, start time in clock ticks), so a reused pid is never mistaken.
fn clone_process(repo: &Repo) -> Option<(u32, u64)> {
    let git = repo.root.join(".git");
    let git = git.to_str().unwrap();
    let mut found = vec![];
    for entry in fs::read_dir("/proc").ok()?.flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|p| p.parse().ok()) else {
            continue;
        };
        let Ok(cmdline) = fs::read(entry.path().join("cmdline")) else {
            continue;
        };
        let args: Vec<_> = cmdline
            .split(|b| *b == 0)
            .map(String::from_utf8_lossy)
            .collect();
        if args.iter().any(|a| a.starts_with("--serve-live")) && args.iter().any(|a| a == git) {
            found.push((pid, started(pid)?));
        }
    }
    assert!(found.len() <= 1, "two clone processes: {found:?}");
    found.pop()
}

/// Field 22 of `/proc/<pid>/stat`, or `None` once the process is gone or a zombie.
fn started(pid: u32) -> Option<u64> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let fields: Vec<_> = stat.rsplit_once(')')?.1.split_whitespace().collect();
    if fields.first() == Some(&"Z") {
        return None;
    }
    fields.get(19)?.parse().ok()
}

/// How long after `from` the process ended, polling `/proc` only.
fn exit_after(process: (u32, u64), from: Instant) -> Duration {
    let by = from + 2 * IDLE + SLACK;
    while started(process.0) == Some(process.1) {
        assert!(Instant::now() < by, "the clone outlived two idle periods");
        thread::sleep(Duration::from_millis(100));
    }
    from.elapsed()
}

/// Direct Stats: the worktree ids of the roots the clone serves.
fn roots(repo: &Repo) -> Option<Vec<String>> {
    let layout = Scratch::open_live_in(&repo.root, Some(repo.runtime.clone())).ok()?;
    let by = Instant::now() + Duration::from_secs(1);
    let owner = socket::ping(&layout, by).ok()?;
    let stats = socket::call(&layout, &owner, &Request::Stats, by)
        .ok()?
        .ok()?;
    Some(
        stats["roots"]
            .as_array()?
            .iter()
            .map(|r| r["worktree"].as_str().unwrap_or_default().to_owned())
            .collect(),
    )
}

/// A hook whose host never reads its output: the write fails, so any
/// offer it held is refused, not accepted. Its exit status is not asserted.
fn unread(repo: &Repo, name: &str, event: &str, extra: Value) {
    let mut payload = object! {
        "cwd" => ".", "session_id" => "s366", "hook_event_name" => event,
        "source" => "startup", "prompt" => "edit x"
    };
    if let (Value::Object(p), Value::Object(e)) = (&mut payload, extra) {
        for (k, v) in e.iter() {
            p.insert(k.clone(), v.clone());
        }
    }
    let mut child = repo
        .cli()
        .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
        .args(["hook", "claude-code", name])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(to_string(&payload).as_bytes()).unwrap();
    drop(stdin);
    child.wait().unwrap();
}

fn pre_edit(repo: &Repo) -> Value {
    let file = repo.root.join("x.test.mjs");
    object! {
        "tool_name" => "Edit",
        "tool_input" => object! {"file_path" => file.to_str().unwrap()}
    }
}

fn batch() -> Value {
    object! {"tool_calls" => vec![object! {"tool_name" => "Edit"}]}
}

/// The cold turn after the stop. Reads its outputs when `read`, else leaves
/// every hook unread. Returns the outputs that told the failure.
fn cold_turn(repo: &Repo, read: bool) -> Vec<String> {
    let mut told = vec![];
    let mut hook = |name: &str, event: &str, extra: Value| {
        if read {
            let out = text(&claude(repo, name, event, extra));
            if out.contains("intentional") {
                told.push(format!("{event}: {out}"));
            }
        } else {
            unread(repo, name, event, extra);
        }
    };
    hook("user-prompt-submit", "UserPromptSubmit", object! {});
    hook("pre-tool-use", "PreToolUse", pre_edit(repo));
    hook("post-tool-batch", "PostToolBatch", batch());
    // The only socket call: before the last use, never after it.
    let mine = worktree(repo);
    let served = roots(repo).expect("a cold hook started the history clone");
    assert!(
        !served.contains(&mine),
        "a stopped root registered: {served:?}"
    );
    hook("stop", "Stop", object! {"stop_hook_active" => false});
    told
}

/// What one case saw, for the report.
#[derive(Debug)]
struct Seen {
    case: &'static str,
    exit: Duration,
    before: Vec<String>,
    after: Vec<String>,
}

/// A failure the daemon stored and nobody was told, then the stop, a cold
/// turn (read or not), the idle exit, and a respawned turn.
fn case(case: &'static str, stop_args: &[&str], read_first: bool) -> Seen {
    let repo = repo(None, ORIGINAL);
    register(&repo);
    saved(&repo);
    edit(&repo, FAILING);
    until("stored failure", &repo, || {
        results(&repo, "x.test.mjs").iter().any(|r| r.2 == "fail")
    });
    stop(&repo, stop_args);
    let ran = runs(&repo, ".test.mjs");
    let numbered = revisions(&repo);

    let before = cold_turn(&repo, read_first);
    let last = Instant::now();
    let process = clone_process(&repo).expect("the history clone runs");
    let exit = exit_after(process, last);
    assert!(clone_process(&repo).is_none(), "{case}: a second clone");

    let after = cold_turn(&repo, true);
    // Validation never started for the stopped root, in either process.
    let context = format!(
        "{case}: runs {:?}, revisions {:?}",
        runs(&repo, ".test.mjs"),
        revisions(&repo)
    );
    assert_eq!(runs(&repo, ".test.mjs"), ran, "{context}");
    assert_eq!(revisions(&repo), numbered, "{context}");
    Seen {
        case,
        exit,
        before,
        after,
    }
}

/// Red before 032-383: each clone left 120 s after its last hook.
#[test]
fn a_stopped_clone_exits_once_idle_and_owed_news_survives_it() {
    let (held, ordinary) = thread::scope(|scope| {
        let held = scope.spawn(|| case("held, unaccepted", &["--until-start"], false));
        let ordinary = scope.spawn(|| case("unchanged ordinary, accepted", &[], true));
        (held.join().unwrap(), ordinary.join().unwrap())
    });
    eprintln!("383 lifetime: {held:#?}\n{ordinary:#?}");
    for seen in [&held, &ordinary] {
        assert!(
            seen.exit >= IDLE - SLACK / 3 && seen.exit <= IDLE + SLACK,
            "{}: exit {:?} after the last hook, {seen:#?}",
            seen.case,
            seen.exit
        );
    }
    // Refused, so still owed: the respawned process tells it once.
    assert_eq!(held.after.len(), 1, "{held:#?}");
    // Accepted by the first process: the next one does not repeat it.
    assert_eq!(ordinary.before.len(), 1, "{ordinary:#?}");
    assert!(ordinary.after.is_empty(), "{ordinary:#?}");
}
