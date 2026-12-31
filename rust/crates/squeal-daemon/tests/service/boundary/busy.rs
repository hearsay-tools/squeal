//! 032-545: the engine lists, or drives a long catch-up, and does not answer
//! a hook in time. The hook still answers within its 1.8 s, with recorded
//! results. The target's configured git holds the engine's thread.
use super::*;
use std::{os::unix::fs::PermissionsExt, path::PathBuf, sync::mpsc};

const GIT: &str = r#"#!/bin/sh
while [ -e "$0.busy" ]; do /bin/sleep 0.01; done
exec /usr/bin/git "$@"
"#;

#[path = "busy/again.rs"]
mod again;
#[path = "busy/commit.rs"]
mod commit;
#[path = "busy/last_look.rs"]
mod last_look;
#[path = "busy/overtaken.rs"]
mod overtaken;
#[path = "busy/own_proof.rs"]
mod own_proof;
#[path = "busy/refused.rs"]
mod refused;
#[path = "busy/slow.rs"]
mod slow;
#[path = "busy/stale.rs"]
mod stale;

fn batch(f: &Fixture, id: &str) -> (Option<String>, Duration) {
    batch_of(f, id, false)
}

fn batch_of(f: &Fixture, id: &str, edited: bool) -> (Option<String>, Duration) {
    batch_in(f, id, "s", edited)
}

pub(super) fn batch_in(
    f: &Fixture,
    id: &str,
    session: &str,
    edited: bool,
) -> (Option<String>, Duration) {
    let tool = Event::PostToolBatch { edited };
    let mut hook = event(Harness::ClaudeCode, "main", None, tool);
    hook.session = session.into();
    let request = Request::Hook {
        registration: id.into(),
        root: f.settings.root.clone(),
        hook: Hook::decode(&hook.encode().unwrap()).unwrap(),
    };
    let began = Instant::now();
    let reply = f
        .service
        .dispatch(request, began + Duration::from_millis(1800));
    let took = began.elapsed();
    match Reply::decode(&reply.unwrap_or_else(|e| panic!("{e:?} after {took:?}"))).unwrap() {
        Reply::Answer {
            report: Some(report),
            answer: Answer::Context(text),
            ..
        } => {
            vote(f, id, &hook, report, true);
            (Some(text.as_str().unwrap().into()), took)
        }
        _ => (None, took),
    }
}

/// The disk of the daemon's log takes no line until `hook` has its answer.
fn beside_a_blocked_log<T>(hook: impl FnOnce() -> T) -> T {
    let (tell, told) = mpsc::channel::<()>();
    let (locked, lock) = mpsc::channel();
    std::thread::scope(|s| {
        // Ends the block also for a hook that waits for it. That one fails.
        let watch = s.spawn(move || {
            let _blocked = crate::scratch::BLOCKED.lock().unwrap();
            locked.send(()).unwrap();
            told.recv_timeout(Duration::from_secs(8)) == Err(mpsc::RecvTimeoutError::Disconnected)
        });
        lock.recv().unwrap();
        let answer = hook();
        drop(tell);
        assert!(watch.join().unwrap(), "the answer waited for the log");
        answer
    })
}

/// What the hooks on this thread wrote to the daemon's log since the last call.
pub(super) fn logged() -> Vec<String> {
    crate::service::hooks::drive::LINES.take()
}

/// The published results, kept in the writer's own connection.
macro_rules! saved {
    ($name:literal) => {
        concat!(
            "CREATE TEMP TABLE ",
            $name,
            "_states AS SELECT * FROM known_states;",
            "CREATE TEMP TABLE ",
            $name,
            "_keys AS SELECT * FROM test_file_keys;",
            "CREATE TEMP TABLE ",
            $name,
            "_moves AS SELECT * FROM transitions;",
        )
    };
}
macro_rules! restored {
    ($name:literal) => {
        concat!(
            "DELETE FROM main.known_states; INSERT INTO main.known_states SELECT * FROM ",
            $name,
            "_states;",
            "DELETE FROM main.test_file_keys; INSERT INTO main.test_file_keys SELECT * FROM ",
            $name,
            "_keys;",
            "DELETE FROM transitions; INSERT INTO transitions SELECT * FROM ",
            $name,
            "_moves;",
        )
    };
}

pub(super) fn write(writer: &writer::Writer, sql: &'static str) {
    let job = Job::new("engine", Priority::Edit, move |tx| tx.execute_batch(sql));
    let done = writer.submit(job).unwrap().wait_until(end());
    assert!(matches!(done, writer::Completion::Committed(())));
}

/// A hook beside an engine that does not answer. `sql` is published after the
/// hook has read the recorded results and before it settles. That is its quick
/// read where this has nothing to say (032-625).
fn beside(f: &Fixture, id: &str, sql: &'static str) -> Option<String> {
    use crate::hook_read::{AFTER_QUIET, AFTER_UNANSWERED};
    let (tell, told) = mpsc::channel();
    for read in [&AFTER_QUIET, &AFTER_UNANSWERED] {
        let (writer, tell) = (f.service.writers[0].clone(), tell.clone());
        read.set(Some(Box::new(move || {
            write(&writer, sql);
            tell.send(()).unwrap();
        })));
    }
    let (text, _) = batch(f, id);
    AFTER_QUIET.take();
    AFTER_UNANSWERED.take();
    assert_eq!(told.try_iter().count(), 1, "reads beside the engine");
    text
}

/// Only an engine that answers can tell a commit.
pub(super) const COMMIT: &str = r#"INSERT INTO meta SELECT 'commit-reports:'||id,
    '{"seen":"abcdef12","reports":[{"commit":"abcdef12","revision":1,"at":1,"failed":"unknown"}]}'
    FROM worktrees;"#;

/// The daemon was last told as another state, so that the store alone cannot
/// end a hook.
const DOUBT: &str = r#"INSERT OR REPLACE INTO meta
    SELECT 'liveness-told:'||id,json_object('s'||char(10)||'main',json('{"state":"starting"}'))
    FROM worktrees;"#;

/// A session starts while its engine still lists: each hook then ended with
/// "hook unavailable". What a hook marks as told is what it has shown, not
/// what was published meanwhile.
#[test]
#[ignore = "requires paired Node executables"]
fn a_publication_beside_the_read_costs_no_hook_and_is_told_later() {
    let (f, id) = live_with(|s| {
        s.git = s.root.parent().unwrap().join("git");
        fs::write(&s.git, GIT).unwrap();
        fs::set_permissions(&s.git, fs::Permissions::from_mode(0o700)).unwrap();
    });
    let start = Origin::Start {
        source: Some("startup".into()),
    };
    lifecycle(&f, Harness::ClaudeCode, "main", start);
    batch(&f, &id).0.expect("the start message");
    let main = &f.service.writers[0];
    let busy = format!("{}.busy", f.settings.git.display());
    write(main, saved!("passed"));
    run(&f, &id, FAIL);
    write(main, saved!("failed"));
    fs::write(&busy, "").unwrap();

    // A failure that appears after a read without news is still told, also
    // when its fix is published after that read. The first hook marks a first
    // pass (032-685), the second one has nothing to mark.
    write(main, restored!("passed"));
    assert_eq!(beside(&f, &id, restored!("failed")), None);
    write(main, restored!("passed"));
    write(main, DOUBT);
    let text = beside(&f, &id, restored!("failed")).expect("the state");
    assert!(!text.contains("x.test.mjs > works"), "{text}");
    let text = beside(&f, &id, restored!("passed")).expect("the recorded failure");
    assert!(text.contains("PASS -> FAIL"), "{text}");

    // Told is the failure, not what replaced it. So its fix is told, once.
    write(main, restored!("failed"));
    fs::remove_file(&busy).unwrap();
    run(&f, &id, PASS);
    let text = batch(&f, &id).0.expect("the fix");
    assert!(text.contains("FAIL -> PASS"), "{text}");
    assert_eq!(batch(&f, &id).0, None);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_busy_engine_costs_no_failure_and_tells_no_old_pass() {
    let (f, id) = live_with(|s| {
        s.git = s.root.parent().unwrap().join("git");
        fs::write(&s.git, GIT).unwrap();
        fs::set_permissions(&s.git, fs::Permissions::from_mode(0o700)).unwrap();
    });
    let busy = PathBuf::from(format!("{}.busy", f.settings.git.display()));
    let test = f.settings.root.join("x.test.mjs");
    lifecycle(
        &f,
        Harness::ClaudeCode,
        "main",
        Origin::Start {
            source: Some("startup".into()),
        },
    );
    let start = batch(&f, &id).0.expect("the start message");
    assert!(start.contains("registered at revision"), "{start}");

    // A recorded failure, and an engine that does not answer.
    run(&f, &id, FAIL);
    fs::write(&busy, "").unwrap();
    let (text, took) = batch(&f, &id);
    let text = text.expect("the recorded failure");
    assert!(took < Duration::from_millis(1800), "{took:?}");
    assert!(
        text.contains("PASS -> FAIL") && text.contains("Recorded at revision"),
        "{text}"
    );
    // It counts as told: not again, nor once the engine confirms it.
    assert_eq!(batch(&f, &id).0, None);
    fs::remove_file(&busy).unwrap();
    assert_eq!(batch(&f, &id).0, None);

    // A recorded pass is not told as the fix of a newer edit.
    run(&f, &id, PASS);
    fs::write(&busy, "").unwrap();
    fs::write(&test, format!("{}//", FAIL)).unwrap();
    logged();
    // The daemon's log says why, and nothing of a hook without news. On a slow
    // machine a hook can have no time left to compare, and the next one is asked.
    let mut line = String::new();
    for _ in 0..5 {
        let (text, took) = beside_a_blocked_log(|| batch(&f, &id));
        assert_eq!(text, None);
        assert!(took < Duration::from_millis(1800), "{took:?}");
        line = logged().pop().expect("a line");
        if took < own_proof::COMPARES || !line.ends_with(own_proof::UNCOMPARED) {
            break;
        }
    }
    let why = "held back x.test.mjs: an input changed on the disk";
    assert!(
        line.contains("no engine answer in ") && line.ends_with(why),
        "{line}"
    );
    fs::remove_file(&busy).unwrap();
    // The confirmed fix is told, once.
    run(&f, &id, PASS);
    let text = batch(&f, &id).0.expect("the fix");
    assert!(text.contains("FAIL -> PASS"), "{text}");
    assert_eq!(batch(&f, &id).0, None);
    assert_eq!(logged(), [""; 0]);
}

/// 032-662: two broken files, and time to read one. The fix of the other is
/// only told by a hook that can prove it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_part_beside_a_busy_engine_counts_the_failures_and_no_fix() {
    let part = |f: &Fixture, id: &str| {
        crate::test_news::cache::PART.set(1);
        let text = batch(f, id).0;
        crate::test_news::cache::PART.take();
        text
    };
    let (f, id) = live_with(|s| {
        s.git = s.root.parent().unwrap().join("git");
        fs::write(&s.git, GIT).unwrap();
        fs::set_permissions(&s.git, fs::Permissions::from_mode(0o700)).unwrap();
        fs::write(s.root.join("y.test.mjs"), PASS).unwrap();
    });
    let busy = PathBuf::from(format!("{}.busy", f.settings.git.display()));
    let both = |text: &str| {
        fs::write(f.settings.root.join("y.test.mjs"), text).unwrap();
        run(&f, &id, text);
        ask(&f, &id, "y.test.mjs");
        landed(&f, &id, "y.test.mjs", text);
        fs::write(&busy, "").unwrap();
    };
    let start = Origin::Start {
        source: Some("startup".into()),
    };
    lifecycle(&f, Harness::ClaudeCode, "main", start);
    batch(&f, &id).0.expect("the start message");
    both(FAIL);
    let text = part(&f, &id).expect("the recorded failures");
    let rest = "1 more test file with recorded changes, 1 more check failing.";
    assert!(text.contains(rest), "{text}");
    assert!(text.contains("[app] x.test.mjs > works"), "{text}");
    assert!(text.contains("workspace not confirmed"), "{text}");
    assert_eq!(part(&f, &id), None);

    fs::remove_file(&busy).unwrap();
    // A state that has not run, as in `fixed` (032-655).
    both(&format!("{PASS}// fixed"));
    let mut told = part(&f, &id).unwrap_or_default();
    assert!(!told.contains("more test file"), "{told}");
    fs::remove_file(&busy).unwrap();
    told += &batch(&f, &id).0.unwrap_or_default();
    for name in ["x.test.mjs", "y.test.mjs"] {
        assert!(told.contains(&format!("[app] {name}")), "{told}");
    }
    assert_eq!(batch(&f, &id).0, None);
}

/// Before its first report an engine looks like a daemon that starts. The
/// daemon runs, so an edit is not told that none does.
#[test]
#[ignore = "requires paired Node executables"]
fn an_engine_without_a_first_report_is_not_told_as_a_missing_daemon() {
    let (f, id) = live_with(|s| {
        s.git = s.root.parent().unwrap().join("git");
        fs::write(&s.git, GIT).unwrap();
        fs::set_permissions(&s.git, fs::Permissions::from_mode(0o700)).unwrap();
    });
    let busy = format!("{}.busy", f.settings.git.display());
    let unregister = Request::Unregister {
        root: f.settings.root.clone(),
        registration: id,
    };
    f.service.dispatch(unregister, end()).unwrap();
    fs::write(&busy, "").unwrap();
    let id = f.register();
    let start = Origin::Start {
        source: Some("startup".into()),
    };
    lifecycle(&f, Harness::ClaudeCode, "main", start);
    let mut told = String::new();
    for _ in 0..3 {
        told += &batch_of(&f, &id, true).0.unwrap_or_default();
    }
    fs::remove_file(&busy).unwrap();
    assert!(told.contains("registered at revision"), "{told}");
    assert!(!told.contains("no daemon is running"), "{told}");
}
