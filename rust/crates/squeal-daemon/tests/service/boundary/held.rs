//! 032-545: a session starts while the store is held longer than a hook waits.
//! The daemon and the other worktrees go on, and the start message is not lost.
use super::*;
use std::sync::mpsc;

pub(super) const HOOK: Duration = Duration::from_millis(1800);

pub(super) fn session_start(f: &Fixture, by: Duration) -> Result<Value, Refusal> {
    let hook = Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: "main".into(),
        action: Lifecycle::Open {
            process: None,
            origin: Origin::Start {
                source: Some("resume".into()),
            },
        },
    };
    let request = checked_request(&f.service, &f.settings, hook);
    f.service.dispatch(request, Instant::now() + by)
}

fn registrations(f: &Fixture) -> i64 {
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        tx.query_row("SELECT count(*) FROM consumers", [], |r| r.get(0))
    })
    .unwrap()
}

fn serving(f: &Fixture, peer: &(Settings, String)) {
    let mut r = f.service.registry.lock().unwrap();
    assert!(!r.failed && !r.stopping);
    r.active(&peer.0.root, &peer.1, end()).unwrap();
}

fn prompt() -> Hook {
    let interactive = Event::Prompt { interactive: true };
    event(Harness::ClaudeCode, "main", None, interactive)
}

fn batch() -> Hook {
    let batch = Event::PostToolBatch { edited: false };
    event(Harness::ClaudeCode, "main", None, batch)
}

/// The registration now stored, before any hook has told it.
fn registered(f: &Fixture) -> Generation {
    let root = f.settings.root.to_str().unwrap();
    let wt = squeal_store::layout::worktree_id_of_real_path(root);
    let key = Key::new(&wt, "s", "main").unwrap();
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| key.resolve(tx))
        .unwrap()
        .unwrap()
        .generation()
        .clone()
}

/// The start message as the answer to this hook, not yet voted on.
fn tells(f: &Fixture, id: &str, hook: &Hook) -> (Generation, ReportId) {
    let Reply::Answer {
        generation: Some(g),
        report: Some(report),
        answer: Answer::Context(text),
    } = call(f, id, hook.clone()).unwrap()
    else {
        panic!("expected the owed start message")
    };
    let text = text.as_str().unwrap();
    assert!(text.contains("registered at revision"), "{text:?}");
    (g, report)
}

/// The next hook of the session tells the start message, once.
pub(super) fn told_once(f: &Fixture, id: &str) -> Generation {
    let hook = prompt();
    let (g, report) = tells(f, id, &hook);
    vote(f, id, &hook, report, true);
    assert_eq!(owed(f, "main"), None);
    assert_eq!(registrations(f), 1);
    g
}

/// Another write of this daemon holds the store while a session starts.
fn behind(hold: Duration, bound: bool) {
    let f = Fixture::new();
    let s = &f.service;
    let id = f.register();
    let peer = stop_expiry::sibling(&f);
    if bound {
        // A resumed session: its earlier slot must be drained first.
        let g = open(s, &f.settings);
        let engine = s.registry.lock().unwrap().engine(&f.settings.root, end());
        restored(s, &engine.unwrap().unwrap(), g);
    }
    wait(|| {
        let stats = s.stats();
        let mut roots = stats["roots"].as_array().unwrap().iter();
        roots.all(|r| !matches!(r["observation"], Value::Null)) && !s.writers[0].stats().active
    });
    let (entered, begun) = mpsc::channel();
    let other = Job::new("other", Priority::Edit, move |_| {
        entered.send(()).unwrap();
        thread::sleep(hold);
        Ok(())
    });
    drop(s.writers[0].submit(other).unwrap());
    begun.recv().unwrap();
    let start = Instant::now();
    assert_eq!(session_start(&f, HOOK), Err(Refusal::Unavailable));
    // Nothing waits past the hook: not the daemon, not another worktree.
    assert!(start.elapsed() < HOOK + Duration::from_millis(500));
    assert_eq!(s.lifecycle.exclusive(end(), || Ok(())), Ok(()));
    serving(&f, &peer);
    thread::sleep((hold + Duration::from_millis(300)).saturating_sub(start.elapsed()));
    // A slow write is not a lost one: every engine goes on (032-546).
    serving(&f, &peer);
    assert_eq!(registrations(&f), i64::from(bound), "withdrawn, not late");
    session_start(&f, end() - Instant::now()).unwrap();
    told_once(&f, &id);
}

#[test]
fn a_start_behind_a_write_of_3_s_is_withdrawn() {
    behind(Duration::from_secs(3), false);
}

#[test]
fn a_resume_behind_a_write_of_3_s_is_withdrawn() {
    behind(Duration::from_secs(3), true);
}

#[test]
fn a_start_behind_a_write_of_10_s_is_withdrawn() {
    behind(Duration::from_secs(10), false);
}

#[test]
fn a_resume_behind_a_write_of_10_s_is_withdrawn() {
    behind(Duration::from_secs(10), true);
}

/// The registration itself has begun and answers after its hook has gone.
fn late(f: &Fixture, id: &str, peer: &(Settings, String), commits: bool) {
    let s = &f.service;
    let (answer, hold) = mpsc::channel();
    *s.lifecycle.hold.lock().unwrap() = Some(hold);
    let result = thread::scope(|scope| {
        let first = scope.spawn(|| session_start(f, Duration::from_millis(300)));
        thread::sleep(Duration::from_millis(900));
        assert!(!first.is_finished());
        // A retry meanwhile neither registers twice nor waits.
        assert_eq!(session_start(f, HOOK), Err(Refusal::Busy));
        serving(f, peer);
        answer.send(commits).unwrap();
        first.join().unwrap()
    });
    assert_eq!(result, Err(Refusal::Unavailable));
    serving(f, peer);
    assert_eq!(registrations(f), i64::from(commits));
    if commits {
        // The one that was saved, not a second one that can be late as well.
        let saved = registered(f);
        assert!(told_once(f, id) == saved);
    } else {
        session_start(f, end() - Instant::now()).unwrap();
        told_once(f, id);
    }
}

/// A session whose registration committed after its hook had gone.
fn untold() -> (Fixture, String, Generation) {
    let f = Fixture::new();
    let id = f.register();
    let (answer, hold) = mpsc::channel();
    *f.service.lifecycle.hold.lock().unwrap() = Some(hold);
    thread::scope(|scope| {
        let first = scope.spawn(|| session_start(&f, Duration::from_millis(300)));
        thread::sleep(Duration::from_millis(400));
        answer.send(true).unwrap();
        assert_eq!(first.join().unwrap(), Err(Refusal::Unavailable));
    });
    let saved = registered(&f);
    (f, id, saved)
}

#[test]
fn a_tool_batch_tells_and_pays_a_late_registration() {
    let (f, id, saved) = untold();
    let hook = batch();
    let (told, report) = tells(&f, &id, &hook);
    assert!(told == saved);
    vote(&f, &id, &hook, report, true);
    assert_eq!(owed(&f, "main"), None);
    assert_eq!(registrations(&f), 1);
    assert!(registered(&f) == saved);
}

/// A hook may have shown it: then its text can be old, so open again.
#[test]
fn a_late_registration_that_was_offered_is_opened_again() {
    for prompts in [false, true] {
        let (f, id, saved) = untold();
        let hook = if prompts { prompt() } else { batch() };
        let (told, report) = tells(&f, &id, &hook);
        assert!(told == saved);
        vote(&f, &id, &hook, report, false);
        assert!(told_once(&f, &id) != saved);
    }
}

/// Two hooks at once: one of them tells it, the session hears it once.
#[test]
fn two_hooks_at_once_tell_a_late_registration_once() {
    let (f, id, _) = untold();
    let told = thread::scope(|scope| {
        let calls = [batch(), batch()].map(|hook| {
            let (f, id) = (&f, &id);
            scope.spawn(move || (call(f, id, hook.clone()), hook))
        });
        calls.map(|c| c.join().unwrap())
    });
    let mut paid = 0;
    for (answer, hook) in told {
        if let Ok(Reply::Answer {
            report: Some(report),
            ..
        }) = answer
        {
            let accepted = true;
            let action = Action::Verdict { report, accepted };
            paid += i32::from(call(&f, &id, Hook { action, ..hook }).is_ok());
        }
    }
    assert!(paid <= 1, "{paid}");
    if paid == 0 {
        told_once(&f, &id);
    }
    assert_eq!((owed(&f, "main"), registrations(&f)), (None, 1));
}

fn late_alone(commits: bool) {
    let f = Fixture::new();
    let id = f.register();
    late(&f, &id, &stop_expiry::sibling(&f), commits);
}

#[test]
fn a_late_commit_is_a_registration_whose_message_the_next_hook_tells() {
    late_alone(true);
}

#[test]
fn a_late_rollback_registers_with_the_next_hook() {
    late_alone(false);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_running_test_of_another_worktree_survives_a_late_answer() {
    const SLOW: &str = "import test from 'node:test';
test('works',()=>new Promise(r=>setTimeout(r,2500)));";
    let (f, id) = live::live();
    fs::write(f.settings.root.join("x.test.mjs"), SLOW).unwrap();
    let files = ["add", "x.test.mjs", "squeal.config.json"];
    repo::git(&f.settings.root, &files);
    repo::git(&f.settings.root, &["commit", "-qm", "slow"]);
    let peer = stop_expiry::sibling(&f);
    let file = || {
        let status = Request::Status {
            root: peer.0.root.clone(),
            registration: peer.1.clone(),
            files: true,
        };
        f.service.dispatch(status, end()).unwrap()["files"][0].clone()
    };
    for commits in [true, false] {
        let (root, registration) = (peer.0.root.clone(), peer.1.clone());
        let refresh = Request::Refresh {
            root: root.clone(),
            registration: registration.clone(),
            files: true,
            rest: false,
        };
        f.service.dispatch(refresh, end()).unwrap();
        let run = Request::Run {
            root,
            registration,
            files: vec![squeal_store::repos::TestFileRef::new("app", "x.test.mjs")],
            promote_ms: 5000,
        };
        f.service.dispatch(run, end()).unwrap();
        wait(|| file()["phase"] == "running");
        late(&f, &id, &peer, commits);
        wait(|| file()["known"]["pass"] == 2 && file()["current"].as_bool() == Some(true));
        if commits {
            // The same again for the other answer, with a session that is new.
            let forget = Lifecycle::EndSession { generation: None };
            let hook = Hook {
                harness: Harness::ClaudeCode,
                session: "s".into(),
                agent: "main".into(),
                action: forget,
            };
            let root = f.settings.root.clone();
            f.service
                .dispatch(Request::HookLifecycle { root, hook }, end())
                .unwrap();
            fs::write(peer.0.root.join("x.test.mjs"), format!("{SLOW}//")).unwrap();
        }
    }
}

/// A vote behind another write that goes on after the end of its hook.
fn vote_behind(hold: Duration) -> (Fixture, String, bool) {
    let f = Fixture::new();
    let id = f.register();
    session_start(&f, end() - Instant::now()).unwrap();
    let hook = event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::Prompt { interactive: true },
    );
    let Reply::Answer {
        report: Some(report),
        ..
    } = call(&f, &id, hook.clone()).unwrap()
    else {
        panic!("expected the start message")
    };
    let (entered, begun) = mpsc::channel();
    let other = Job::new("other", Priority::Edit, move |_| {
        entered.send(()).unwrap();
        thread::sleep(hold);
        Ok(())
    });
    let other = f.service.writers[0].submit(other).unwrap();
    begun.recv().unwrap();
    let vote = Request::Hook {
        registration: id.clone(),
        root: f.settings.root.clone(),
        hook: Hook {
            action: Action::Verdict {
                report,
                accepted: true,
            },
            ..hook
        },
    };
    let by = Instant::now() + Duration::from_millis(1800);
    let counts = f.service.dispatch(vote, by).is_ok();
    assert!(!f.service.registry.lock().unwrap().failed);
    drop(other.wait_until(end()));
    (f, id, counts)
}

#[test]
fn a_vote_behind_a_write_of_2_s_counts() {
    let (f, _, counts) = vote_behind(Duration::from_secs(2));
    assert!(counts);
    assert_eq!(owed(&f, "main"), None);
}

/// Longer than a vote waits: the session is not muted, the news is owed.
#[test]
fn a_vote_behind_a_write_of_4_s_is_withdrawn_and_its_news_told_again() {
    let (f, id, counts) = vote_behind(Duration::from_secs(4));
    assert!(!counts);
    assert_eq!(owed(&f, "main"), Some(false));
    told_once(&f, &id);
}
