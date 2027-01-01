//! 032-690: only an engine that answers can tell the report of a commit. While
//! it does not, a hook with nothing else to tell stays with the store, and does
//! not read everything for a line that it cannot say.
use super::super::settling::tree::*;
use super::*;

#[path = "commit/told.rs"]
mod told;

const LINE: &str = "Commit abcdef1: no report (unknown)";
/// The pause of the agent of these tests.
const PAUSED: &str = "s\nmain\ncommit";

/// A worktree with a check for the Stop, so that a message names commits.
fn grouped() -> (Fixture, Tree) {
    let (f, t) = start(peer_config());
    let config = t.root.join("squeal.config.json");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(config, text.replace(r#""at":"edit""#, r#""at":"stop""#)).unwrap();
    t.edit(&f, "a.test.mjs", "grouped", "pass");
    t.batch(&f).unwrap();
    t.silent(&f);
    (f, t)
}

/// `b` runs and does not settle, `c` has a change that the engine does not
/// know yet, and a commit has its report.
fn owed(f: &Fixture, t: &Tree) {
    t.window(f, "b.test.mjs");
    t.stands(f);
    fs::write(t.root.join("c.test.mjs"), format!("{PASS}// newer")).unwrap();
    let handle = t.handle(f);
    assert!(handle.fresh(end()).is_err());
    wait(|| handle.last().is_ok_and(|o| !o.ready && !o.stands));
    super::write(&f.service.writers[0], COMMIT);
    logged();
}

fn released(f: &Fixture, t: &Tree) {
    t.release("testFiles");
    for name in ["b.test.mjs", "c.test.mjs"] {
        t.settled(f, name, "pass");
    }
}

/// The text of the next hook. One that waited in vain for the commit, as on a
/// slow computer, ends the asking for a while (032-716). Then that is over.
fn told(f: &Fixture, t: &Tree) -> String {
    let handle = t.handle(f);
    for _ in 0..5 {
        handle.unpause(PAUSED);
        if let Some(text) = t.batch(f).unwrap() {
            return text;
        }
        assert!(handle.paused(PAUSED), "silent without a wait in vain");
    }
    panic!("no hook told the commit")
}

/// How many of `n` hooks read in full beside an engine without an answer.
fn full_reads(n: usize, hook: impl Fn()) -> usize {
    let one = || {
        crate::hook_read::AFTER_UNANSWERED.set(Some(Box::new(|| ())));
        hook();
        crate::hook_read::AFTER_UNANSWERED.take().is_none()
    };
    (0..n).filter(|_| one()).count()
}

/// How many of `n` hooks asked the engine for an answer.
fn asks(n: usize, hook: impl Fn()) -> usize {
    use crate::registration::AFTER_FRESH_SENT;
    let one = || {
        AFTER_FRESH_SENT.set(Some(Box::new(|| ())));
        hook();
        AFTER_FRESH_SENT.take().is_none()
    };
    (0..n).filter(|_| one()).count()
}

/// `None` for an answer without a text.
fn ended(f: &Fixture, t: &Tree, event: Event) -> Option<String> {
    let hook = super::event(Harness::ClaudeCode, "main", None, event);
    let mut last = t.hook(f, &hook);
    while let Ok(Reply::Pending { wait, retry_ms }) = last {
        thread::sleep(Duration::from_millis(retry_ms.into()));
        let action = Action::Poll(wait);
        last = t.hook(
            f,
            &Hook {
                action,
                ..hook.clone()
            },
        );
    }
    let Ok(Reply::Answer { answer, report, .. }) = last else {
        panic!("no answer: {:?}", last.err())
    };
    if let Some(report) = report {
        t.accept(f, &hook, report);
    }
    match answer {
        Answer::Context(text) | Answer::Block(text) => Some(text.as_str().unwrap().into()),
        _ => None,
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_commit_that_no_hook_can_tell_yet_costs_no_full_read() {
    let (f, t) = grouped();
    owed(&f, &t);
    assert_eq!(full_reads(5, || t.silent(&f)), 0);
    assert_eq!(logged(), [""; 0]);
    released(&f, &t);
    let text = told(&f, &t);
    assert!(text.contains(LINE), "{text}");
    t.silent(&f);
}

/// The first answer is that of a Stop or of a prompt.
#[test]
#[ignore = "requires paired Node executables"]
fn the_first_hook_with_an_answer_tells_the_commit_once() {
    let stop = Event::Stop {
        active: false,
        guarded: false,
    };
    for event in [stop, Event::Prompt { interactive: true }] {
        let (f, t) = grouped();
        owed(&f, &t);
        assert_eq!(full_reads(2, || t.silent(&f)), 0);
        released(&f, &t);
        let text = ended(&f, &t, event).expect("the commit");
        assert!(text.contains(LINE), "{text}");
        t.silent(&f);
    }
}

/// Spec 019: a session that registers after a commit is not told an older one,
/// also when it goes on after its end. It hears the next one, once.
#[test]
#[ignore = "requires paired Node executables"]
fn a_session_that_goes_on_hears_of_later_commits() {
    let (f, t) = grouped();
    owed(&f, &t);
    t.silent(&f);
    let hook = Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: "main".into(),
        action: Lifecycle::EndSession { generation: None },
    };
    let request = Request::HookLifecycle {
        root: t.root.clone(),
        hook,
    };
    f.service.dispatch(request, end()).unwrap();
    let start = Origin::Start {
        source: Some("resume".into()),
    };
    lifecycle(&f, Harness::ClaudeCode, "main", start);
    let mut told = t.batch(&f).unwrap().expect("the start message");
    released(&f, &t);
    let mut later = || {
        for _ in 0..3 {
            t.handle(&f).unpause(PAUSED);
            told += &t.batch(&f).unwrap().unwrap_or_default();
        }
        std::mem::take(&mut told)
    };
    let text = later();
    assert!(!text.contains("Commit "), "{text}");
    let next = "UPDATE meta SET value=replace(value,'abcdef12','fedcba98')
        WHERE key LIKE 'commit-reports:%'";
    super::write(&f.service.writers[0], next);
    let text = later();
    let line = LINE.replace("abcdef1", "fedcba9");
    assert_eq!(text.matches(&line).count(), 1, "{text}");
}

/// The engine's thread is held: it says nothing, not even that it cannot.
#[test]
#[ignore = "requires paired Node executables"]
fn a_held_engine_costs_no_full_read_for_a_commit() {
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
    while batch(&f, &id).0.is_some() {}
    let busy = format!("{}.busy", f.settings.git.display());
    fs::write(&busy, "").unwrap();
    super::write(&f.service.writers[0], COMMIT);
    assert_eq!(full_reads(5, || assert_eq!(batch(&f, &id).0, None)), 0);
    fs::remove_file(&busy).unwrap();
    // One wait in vain is enough for a while (032-716). Then that is over.
    let active = |root: &Path| f.service.registry.lock().unwrap().active(root, &id, end());
    let engine = active(&f.settings.root).unwrap();
    assert!(engine.handle.paused(PAUSED));
    engine.handle.unpause(PAUSED);
    // Without a check that is no part of an edit no message names a commit,
    // and a hook only marks it.
    let marked = || {
        let sql = "SELECT EXISTS(SELECT 1 FROM meta WHERE key LIKE 'commit-told:%')";
        writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
            tx.query_row(sql, [], |r| r.get::<_, bool>(0))
        })
        .unwrap()
    };
    assert!(!marked());
    logged();
    wait(|| batch(&f, &id).0.is_none() && marked());
    // The log says what the full read of a silent hook was for.
    let line = logged().pop().expect("a line");
    let why = " for the report of a commit, engine answered in ";
    assert!(line.contains(why), "{line}");
    assert!(line.ends_with("; nothing to tell"), "{line}");
    assert_eq!(batch(&f, &id).0, None);
    assert_eq!(logged(), [""; 0]);
}

/// The wait for the engine to see a commit is not in the time of the hook's own
/// work (032-715). The log names it, also where the hook had nothing to tell.
#[test]
#[ignore = "requires paired Node executables"]
fn the_log_names_the_wait_for_a_moved_head() {
    let (f, t) = start(peer_config());
    t.window(&f, "b.test.mjs");
    let hook = || {
        let tool = Event::PostToolBatch { edited: true };
        let hook = super::event(Harness::ClaudeCode, "main", None, tool);
        logged();
        let reply = t.hook(&f, &hook).unwrap();
        assert!(matches!(reply, Reply::Answer { report: None, .. }));
        logged()
    };
    assert_eq!(hook(), [""; 0]);
    repo::git(
        &t.root,
        &["commit", "-q", "--allow-empty", "-m", "the agent's"],
    );
    let lines = hook();
    let named = |l: &String| l.contains(" ms for a moved HEAD, ") && l.ends_with("nothing to tell");
    assert!(lines.len() == 1 && lines.iter().all(named), "{lines:?}");
}

/// A person who sees slow tool calls finds in the log where the time went, for
/// each request of the hook (032-715).
#[test]
#[ignore = "requires paired Node executables"]
fn the_log_names_the_parts_of_a_slow_hook_and_of_its_vote() {
    use crate::{
        registration::AFTER_FRESH_SENT,
        took::{Part, hook::LINES, part},
    };
    let (f, t) = start(peer_config());
    t.edit(&f, "a.test.mjs", "news", "fail");
    let held = || thread::sleep(Duration::from_millis(160));
    let ms = |line: &str, part: &str| -> u64 {
        let (_, rest) = line.split_once(&format!(" {part} ")).unwrap();
        rest.split([',', ' ']).next().unwrap().parse().unwrap()
    };
    let slow = |name: &str| {
        let start = format!("slow hook, {name}, ");
        let lines = LINES.take();
        lines.into_iter().find(|l| l.starts_with(&start)).unwrap()
    };
    LINES.take();
    AFTER_FRESH_SENT.set(Some(Box::new(held)));
    let tool = Event::PostToolBatch { edited: false };
    let hook = super::event(Harness::ClaudeCode, "main", None, tool);
    let Ok(Reply::Answer {
        report: Some(report),
        ..
    }) = t.hook(&f, &hook)
    else {
        panic!("expected news")
    };
    let line = slow("after a tool");
    assert!(ms(&line, "engine") >= 160, "{line}");

    let action = Action::Verdict {
        report,
        accepted: true,
    };
    let vote = Request::Hook {
        root: t.root.clone(),
        registration: t.id.clone(),
        hook: Hook { action, ..hook },
    };
    let watch = crate::took::hook::Hook::of(&vote).unwrap();
    watch.run(&f.service.scratch, || part(Part::Stored, held));
    let line = slow("vote");
    assert!(ms(&line, "stored") >= 160, "{line}");
    let status = Request::Stats;
    assert!(crate::took::hook::Hook::of(&status).is_none());
}

/// 032-716: beside a run that settles the engine answers at its end. A hook
/// that owes only the report of a commit does not wait for that.
#[test]
#[ignore = "requires paired Node executables"]
fn a_commit_is_nothing_to_wait_for_beside_a_settling_run() {
    let (f, t) = grouped();
    t.window(&f, "b.test.mjs");
    t.stands(&f);
    super::write(&f.service.writers[0], COMMIT);
    // As in a large repository: a hook would have the time to wait for it.
    t.handle(&f).compared_in(250);
    assert_eq!(asks(4, || t.silent(&f)), 0);
    t.release("testFiles");
    t.settled(&f, "b.test.mjs", "pass");
    let text = told(&f, &t);
    assert!(text.contains(LINE), "{text}");
    t.silent(&f);
}

/// The pause is for the report of a commit alone: a failure and a fix are told
/// at once, and the end of the turn still has the report (032-716).
#[test]
#[ignore = "requires paired Node executables"]
fn a_pause_for_a_commit_holds_back_neither_other_news_nor_a_stop() {
    let (f, t) = grouped();
    super::write(&f.service.writers[0], COMMIT);
    t.handle(&f).pause(PAUSED.into());
    assert_eq!(asks(2, || t.silent(&f)), 0);
    t.edit(&f, "a.test.mjs", "broken", "fail");
    let text = t.batch(&f).unwrap().expect("the failure");
    assert!(text.contains(FAILED), "{text}");
    t.edit(&f, "a.test.mjs", "fixed", "pass");
    let text = t.batch(&f).unwrap().expect("the fix");
    assert!(text.contains("a.test.mjs"), "{text}");

    let (f, t) = grouped();
    super::write(&f.service.writers[0], COMMIT);
    t.handle(&f).pause(PAUSED.into());
    assert_eq!(asks(2, || t.silent(&f)), 0);
    let stop = Event::Stop {
        active: false,
        guarded: false,
    };
    let text = ended(&f, &t, stop).expect("the commit");
    assert!(text.contains(LINE), "{text}");
    t.silent(&f);
}
