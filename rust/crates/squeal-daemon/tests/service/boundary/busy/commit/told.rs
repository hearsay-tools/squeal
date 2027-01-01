//! 032-1376: the hook that asked first has gone before the engine looked. Each
//! session hears of the commit all the same, and only once.
use super::*;
use crate::registration::{AT_TURN, TURN_WAITED};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

const SESSIONS: [&str; 2] = ["s", "other"];

fn batch(f: &Fixture, t: &Tree, session: &str) -> String {
    let tool = Event::PostToolBatch { edited: true };
    let mut hook = super::super::event(Harness::ClaudeCode, "main", None, tool);
    hook.session = session.into();
    // One wait in vain ends the asking for a while (032-716).
    t.handle(f).unpause(&format!("{session}\nmain\ncommit"));
    let Ok(Reply::Answer { answer, report, .. }) = t.hook(f, &hook) else {
        return String::new();
    };
    if let Some(report) = report {
        t.accept(f, &hook, report);
    }
    match answer {
        Answer::Context(text) => text.as_str().unwrap().into(),
        _ => String::new(),
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_commit_whose_hook_has_gone_is_told_once_to_each_session() {
    let (f, t) = grouped();
    // The other session registers, and has nothing more to hear.
    wait(|| batch(&f, &t, SESSIONS[1]).is_empty());
    let commit = ["commit", "-q", "--allow-empty", "-m", "the agent's"];
    repo::git(&t.root, &commit);
    let head = squeal_presence::read_git_head(&t.root).unwrap().unwrap();
    let gone = Instant::now() + Duration::from_millis(1);
    t.handle(&f).sync_on_head_move(gone);
    let stored = || {
        let sql = "SELECT EXISTS(SELECT 1 FROM meta WHERE key LIKE 'commit-reports:%'
            AND json_extract(value,'$.seen')=?)";
        writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
            tx.query_row(sql, [&head], |r| r.get::<_, bool>(0))
        })
        .unwrap()
    };
    wait(stored);
    let line = format!("Commit {}", &head[..7]);
    let mut told = [String::new(), String::new()];
    wait(|| {
        for (told, session) in told.iter_mut().zip(SESSIONS) {
            *told += &batch(&f, &t, session);
        }
        told.iter().all(|t| t.contains(&line))
    });
    for _ in 0..5 {
        for (told, session) in told.iter_mut().zip(SESSIONS) {
            *told += &batch(&f, &t, session);
        }
    }
    for told in told {
        assert_eq!(told.matches(&line).count(), 1, "{told}");
    }
}

/// Nobody waits for the look any more. The next hook is not refused for it.
#[test]
#[ignore = "requires paired Node executables"]
fn the_look_for_a_commit_gives_way_to_a_hook() {
    let (f, t) = grouped();
    let handle = t.handle(&f);
    wait(|| handle.fresh(end()).is_ok_and(|e| e.fresh));
    let before = t.held("testFiles");
    t.hold("testFiles");
    let commit = ["commit", "-q", "--allow-empty", "-m", "the agent's"];
    repo::git(&t.root, &commit);
    handle.sync_on_head_move(Instant::now() + Duration::from_millis(1));
    wait(|| t.held("testFiles") > before);
    let soon = Instant::now() + Duration::from_millis(100);
    let refused = handle.fresh(soon).err().map(|e| e.kind());
    assert_eq!(refused, Some(std::io::ErrorKind::TimedOut));
    t.release("testFiles");
    wait(|| handle.fresh(end()).is_ok_and(|e| e.fresh));
}

/// While this file is there, no report of a commit gets its tree from Git.
const NO_TREE: &str = "no-tree";

/// The checks run after a commit. The last edit breaks `a`, and nothing has run
/// for it yet.
fn breaks() -> (Fixture, Tree) {
    use std::os::unix::fs::PermissionsExt;
    let mut f = Fixture::new();
    let root = f.settings.root.clone();
    let home = root.parent().unwrap().join("lane");
    files(&root, &["app"]);
    lane(&mut f.settings, home.clone(), peer_config());
    let config = root.join("squeal.config.json");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, text.replace(r#""at":"edit""#, r#""at":"commit""#)).unwrap();
    repo::git(&root, &["add", "."]);
    repo::git(&root, &["commit", "-qm", "initial"]);
    f.settings.git = home.join("slow-git");
    let text = format!(
        r#"#!/bin/sh
n=0
while [ "$1 $4" = 'ls-tree --full-tree' ] && [ -e {:?} ] && [ $n -lt 3000 ]; do
    /bin/sleep 0.01
    n=$((n + 1))
done
exec /usr/bin/git "$@"
"#,
        home.join(NO_TREE)
    );
    fs::write(&f.settings.git, text).unwrap();
    fs::set_permissions(&f.settings.git, fs::Permissions::from_mode(0o700)).unwrap();
    let id = f.register();
    let session = SESSIONS[0].into();
    let t = Tree {
        root,
        home,
        id,
        session,
    };
    t.introduce(&f);
    wait(|| batch(&f, &t, SESSIONS[1]).is_empty());
    let handle = t.handle(&f);
    let before = handle.last().unwrap().revision;
    fs::write(t.home.join("fails"), "a.test.mjs").unwrap();
    fs::write(t.root.join("a.test.mjs"), format!("{PASS}// broken")).unwrap();
    let rests = |o: crate::registration::Observation| o.ready && !o.running;
    wait(|| handle.last().is_ok_and(|o| o.revision > before && rests(o)));
    (f, t)
}

/// What the end of the turn of `session` says. Whether it waited for a commit,
/// and if so, whether the report and its runs came in that time: on a slow
/// computer they may not, and the next tool tells them.
fn turn(f: &Fixture, t: &Tree, session: &str, event: Event) -> (String, Option<bool>) {
    TURN_WAITED.take();
    let time = Duration::from_secs(8);
    let mut hook = super::super::event(Harness::ClaudeCode, "main", None, event);
    hook.session = session.into();
    let mut reply = t.hook_in(f, &hook, time);
    while let Ok(Reply::Pending { wait, retry_ms }) = reply {
        thread::sleep(Duration::from_millis(retry_ms.into()));
        let action = Action::Poll(wait);
        let poll = Hook {
            action,
            ..hook.clone()
        };
        reply = t.hook_in(f, &poll, time);
    }
    let waited = TURN_WAITED.take();
    let Ok(Reply::Answer { answer, report, .. }) = reply else {
        panic!("no answer: {:?}", reply.err())
    };
    if let Some(report) = report {
        t.accept(f, &hook, report);
    }
    match answer {
        Answer::Context(text) | Answer::Block(text) => (text.as_str().unwrap().into(), waited),
        _ => (String::new(), waited),
    }
}

const STOP: Event = Event::Stop {
    active: false,
    guarded: false,
};

/// The time that a turn waits.
const WAIT: Duration = Duration::from_millis(500);

/// The tool after the commit waits in vain, and the next one not at all. The
/// turn that ends then waits for the report, as each session's. What comes in
/// that time it tells, and the next tool what comes later.
#[test]
#[ignore = "requires paired Node executables"]
fn a_turn_that_ends_before_the_report_tells_what_the_commit_broke() {
    for comes in [true, false] {
        let (f, t) = breaks();
        let held = t.home.join(NO_TREE);
        fs::write(&held, "").unwrap();
        repo::git(&t.root, &["commit", "-qam", "break"]);
        let mut told = [String::new(), String::new()];
        for _ in 0..2 {
            told[0] += &batch(&f, &t, SESSIONS[0]);
        }
        assert_eq!(told, ["", ""], "{comes}: there is no report yet");
        let (f, t, held, waiting) = (&f, &t, &held, &Arc::new(AtomicUsize::new(0)));
        let ends: [_; 2] = thread::scope(|scope| {
            let one = |session| {
                scope.spawn(move || {
                    let (held, waiting) = (held.clone(), waiting.clone());
                    // The report comes once both of them wait.
                    let both = move || {
                        waiting.fetch_add(1, Ordering::SeqCst);
                        crate::poll::until(end(), 2, || waiting.load(Ordering::SeqCst) == 2);
                        if comes {
                            let _ = fs::remove_file(held);
                        }
                        WAIT
                    };
                    AT_TURN.set(Some(Box::new(both)));
                    turn(f, t, session, STOP)
                })
            };
            SESSIONS.map(one).map(|turn| turn.join().unwrap())
        });
        for (told, (text, waited)) in told.iter_mut().zip(ends) {
            let says = text.contains(FAILED);
            println!("the report comes: {comes}, in time: {waited:?}, told: {says}");
            let in_time = waited.expect("the turn ended without a wait");
            assert!(says || !in_time, "{text:?}");
            assert!(comes || !says && !in_time, "{text:?}");
            // macOS runners are at times too slow for the 0.5 s.
            assert!(!comes || in_time || cfg!(target_os = "macos"), "late");
            *told += &text;
        }
        let _ = fs::remove_file(held);
        wait(|| {
            for (told, session) in told.iter_mut().zip(SESSIONS) {
                *told += &batch(f, t, session);
            }
            told.iter().all(|t| t.contains(FAILED))
        });
        for (told, session) in told.iter_mut().zip(SESSIONS) {
            *told += &batch(f, t, session);
            assert_eq!(told.matches(FAILED).count(), 1, "{comes}: {told}");
        }
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_prompt_before_the_report_tells_what_the_commit_broke() {
    let (f, t) = breaks();
    let held = t.home.join(NO_TREE);
    fs::write(&held, "").unwrap();
    repo::git(&t.root, &["commit", "-qam", "break"]);
    assert_eq!(batch(&f, &t, SESSIONS[0]), "");
    // As long as this computer needs, so that it always comes in time.
    AT_TURN.set(Some(Box::new(move || {
        fs::remove_file(held).unwrap();
        Duration::from_secs(6)
    })));
    let prompt = Event::Prompt { interactive: true };
    let (text, waited) = turn(&f, &t, SESSIONS[0], prompt);
    assert_eq!(waited, Some(true));
    assert!(text.contains(FAILED), "{text:?}");
}

/// A turn waits for no commit that no tool asked for, and for none that is
/// told. The check is for the commit: one for the Stop would run in it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_turn_without_a_commit_to_come_does_not_wait() {
    let (f, t) = breaks();
    let ends = |when: &str| {
        let waited = turn(&f, &t, SESSIONS[0], STOP).1;
        println!("{when}: {waited:?}");
        assert_eq!(waited, None, "{when}");
    };
    ends("no commit");
    repo::git(&t.root, &["commit", "-qam", "break"]);
    ends("no tool has asked");
    wait(|| batch(&f, &t, SESSIONS[0]).contains("Commit "));
    ends("it has its report");
}
