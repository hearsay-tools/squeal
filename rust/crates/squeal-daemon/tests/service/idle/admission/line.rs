//! 032-1429: a waiting hook sleeps on the connection of its last poll. The
//! daemon keeps that open only while nothing can bring news to the session.
use super::*;
use std::{io::Read, os::unix::net::UnixStream};

/// The hook's end of a connection that the daemon was offered to keep.
struct Line(UnixStream);

impl Line {
    fn open(&self) -> bool {
        self.0.set_nonblocking(true).unwrap();
        match (&self.0).read(&mut [0]) {
            Err(e) => e.kind() == std::io::ErrorKind::WouldBlock,
            Ok(n) => {
                assert_eq!(n, 0);
                false
            }
        }
    }
}

impl Session<'_> {
    /// As the daemon does after the answer that named `wait`.
    fn leaves(&self, wait: &WaitId) -> Line {
        let (kept, line) = UnixStream::pair().unwrap();
        let root = &self.f.settings.root;
        self.f.service.hold(root, &self.registration, wait, kept);
        Line(line)
    }
    fn polled(&self, wait: WaitId) -> WaitId {
        pending(self.call(Action::Poll(wait)).unwrap())
    }
    /// A waiter as Claude Code starts it, past its first poll after the turn.
    fn sleeper(&self) -> WaitId {
        self.seed(Idle::default());
        self.polled(pending(admit(self).unwrap()))
    }
}

fn quiet_end(s: &Session<'_>) {
    during(s, silent(), |_| ());
}

#[test]
fn a_line_stays_open_until_a_write_to_its_own_session() {
    let f = Fixture::new();
    let id = f.register();
    let s = Session::new(&f, &id, "s", Harness::ClaudeCode);
    let other = Session::new(&f, &id, "other", Harness::ClaudeCode);
    let (mine, its) = (s.sleeper(), other.sleeper());
    let (line, its_line) = (s.leaves(&mine), other.leaves(&its));
    f.service.tick(Instant::now());
    assert!(line.open() && its_line.open());
    quiet_end(&s);
    assert!(!line.open(), "a late end can leave more");
    assert!(its_line.open(), "nothing for the other session");
    // The sleeper asks again, with the name that it has.
    let next = s.polled(mine);
    let line = s.leaves(&next);
    assert!(line.open());
    during(&s, Write::Prompt, |_| ());
    assert!(!line.open(), "the prompt ends the wait");
    assert!(matches!(s.call(Action::Poll(next)), Err(Refusal::Conflict)));
    assert!(its_line.open());
    other.call(Action::Cancel(its)).unwrap();
    assert!(!its_line.open());
}

/// Another program can write into the store itself, as the hooks of the stable
/// do, and only a question finds that. So a waiter in a turn asks every 5 s.
#[test]
fn a_waiter_in_a_turn_learns_of_an_end_that_somebody_else_wrote() {
    let f = Fixture::new();
    let s = Session::new(&f, &f.register(), "s", Harness::ClaudeCode);
    let wait = s.polled(pending(admit(&s).unwrap()));
    let line = s.leaves(&wait);
    let kept = Instant::now();
    f.service.tick(kept + Duration::from_millis(4_500));
    assert!(line.open(), "in its turn");
    let store = f.service.scratch.database(StoreKind::Main).unwrap();
    let ended = rusqlite::Connection::open(store).unwrap().execute(
        r#"UPDATE meta SET value=replace(value,'"in-turn"','"idle"') WHERE value LIKE '%"in-turn"%'"#,
        [],
    );
    assert_eq!(ended.unwrap(), 1);
    f.service.tick(kept + Duration::from_secs(5));
    assert!(!line.open(), "it asks again");
    let wait = s.polled(wait);
    let line = s.leaves(&wait);
    f.service.tick(Instant::now() + Duration::from_secs(50));
    assert!(line.open(), "idle");
}

#[test]
fn the_end_of_the_turn_lets_go_at_once() {
    let f = Fixture::new();
    let s = Session::new(&f, &f.register(), "s", Harness::ClaudeCode);
    let wait = s.polled(pending(admit(&s).unwrap()));
    let line = s.leaves(&wait);
    assert!(line.open());
    quiet_end(&s);
    assert!(!line.open());
}

#[test]
fn a_write_between_the_answer_and_the_hold_lets_go_at_once() {
    let f = Fixture::new();
    let s = Session::new(&f, &f.register(), "s", Harness::ClaudeCode);
    let wait = s.sleeper();
    quiet_end(&s);
    assert!(!s.leaves(&wait).open());
    let next = s.polled(wait.clone());
    assert!(!s.leaves(&wait).open(), "an answer of before");
    let line = s.leaves(&next);
    assert!(line.open());
    let last = s.polled(next);
    assert!(!line.open(), "the next poll has its own");
    s.call(Action::Cancel(last.clone())).unwrap();
    assert!(!s.leaves(&last).open(), "no such wait");
}

#[test]
fn a_wait_without_a_proven_turn_is_not_held() {
    let f = Fixture::new();
    let s = Session::new(&f, &f.register(), "s", Harness::ClaudeCode);
    let unstamped = s.park();
    assert!(!s.leaves(&unstamped).open());
}

#[test]
fn a_line_ends_with_the_engine() {
    let f = Fixture::new();
    let id = f.register();
    let s = Session::new(&f, &id, "s", Harness::ClaudeCode);
    let wait = s.sleeper();
    let line = s.leaves(&wait);
    assert!(line.open());
    f.service.unregister(&f.settings.root, &id, end()).unwrap();
    super::wait(|| {
        f.service.tick(Instant::now());
        !line.open()
    });
    assert!(!s.leaves(&wait).open());
}

fn owed(s: &Session<'_>) {
    s.seed(Idle {
        new_test_files: true,
        ..Idle::default()
    });
}

/// Polls until the daemon keeps the line, as the hook does.
fn sleeps(s: &Session<'_>, mut wait: WaitId) -> (WaitId, Line) {
    let mut kept = None;
    super::wait(|| {
        wait = s.polled(wait.clone());
        let line = s.leaves(&wait);
        let open = line.open();
        kept = open.then_some(line);
        open
    });
    (wait, kept.unwrap())
}

#[test]
#[ignore = "requires paired Node executables"]
fn files_owed_are_asked_for_while_they_run_and_slept_on_while_nothing_does() {
    let l = Live::new();
    let s = l.session("s", Harness::ClaudeCode);
    l.edit("import test from 'node:test';test('first error',()=>{});");
    l.settled();
    owed(&s);
    let first = pending(admit(&s).unwrap());
    let (wait, line) = sleeps(&s, first);
    l.f.service.tick(Instant::now());
    assert!(line.open());
    l.blocked();
    super::wait(|| {
        l.f.service.tick(Instant::now());
        !line.open()
    });
    // It runs: the end of this run is news that no write has to tell of first.
    let wait = s.polled(wait);
    assert!(!s.leaves(&wait).open());
    l.release();
    s.call(Action::Cancel(s.polled(wait))).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_move_between_the_look_and_the_hold_lets_go_at_once() {
    let l = Live::new();
    let s = l.session("s", Harness::ClaudeCode);
    l.edit("import test from 'node:test';test('first error',()=>{});");
    l.settled();
    owed(&s);
    let first = pending(admit(&s).unwrap());
    let (wait, line) = sleeps(&s, first);
    drop(line);
    l.blocked();
    assert!(!s.leaves(&wait).open());
    l.release();
}

/// A session has its own rows in each worktree, and only the daemon's own book
/// writes them: what is written elsewhere is no news here.
#[test]
fn writes_of_another_worktree_leave_the_sleeper_alone() {
    let f = Fixture::new();
    let s = Session::new(&f, &f.register(), "s", Harness::ClaudeCode);
    let wait = s.sleeper();
    let line = s.leaves(&wait);
    let mut linked = f.settings.clone();
    let root = linked.root.clone();
    repo::git(&root, &["worktree", "add", "-q", "--detach", "../other"]);
    linked.root = root.parent().unwrap().join("other");
    f.service.register(linked.clone(), None, end()).unwrap();
    assert!(line.open(), "another worktree alone is no news");
    let start = |session: &str| {
        let hook = Hook {
            session: session.into(),
            agent: "main".into(),
            harness: Harness::ClaudeCode,
            action: Lifecycle::Open {
                origin: Origin::Start { source: None },
                process: None,
            },
        };
        let root = linked.root.clone();
        let request = Request::HookLifecycle { root, hook };
        f.service.dispatch(request, end()).unwrap();
    };
    start("peer");
    assert!(line.open(), "nor another session there");
    start("s");
    assert!(line.open(), "nor this one, which has other rows there");
    let wait = s.polled(wait);
    s.call(Action::Cancel(wait)).unwrap();
}

#[test]
fn the_end_of_the_session_ends_the_sleep() {
    let f = Fixture::new();
    let s = Session::new(&f, &f.register(), "s", Harness::ClaudeCode);
    let wait = s.sleeper();
    let line = s.leaves(&wait);
    assert!(line.open());
    let hook = Hook {
        session: "s".into(),
        agent: "main".into(),
        harness: Harness::ClaudeCode,
        action: Lifecycle::EndSession {
            generation: Some(s.who.action.clone()),
        },
    };
    let root = f.settings.root.clone();
    let request = Request::HookLifecycle { root, hook };
    f.service.dispatch(request, end()).unwrap();
    assert!(!line.open());
    assert!(s.call(Action::Poll(wait)).is_err());
}

/// Whoever asks for it: the note of a runner that stopped listing, for one, is
/// no step of the engine.
#[test]
#[ignore = "requires paired Node executables"]
fn each_changed_row_of_the_worktree_lets_go_and_none_of_another() {
    let l = Live::new();
    let s = l.session("s", Harness::ClaudeCode);
    l.edit("import test from 'node:test';test('first error',()=>{});");
    l.settled();
    owed(&s);
    let (_, line) = sleeps(&s, pending(admit(&s).unwrap()));
    let root = l.f.settings.root.to_str().unwrap();
    let write = |name: String| {
        let key = format!("032-1429:{name}");
        let put = move |tx: &rusqlite::Transaction<'_>| {
            tx.execute("INSERT INTO main.meta VALUES(?,'')", [&key])
        };
        let job = Job::new(name, Priority::Edit, put);
        let mut ticket = l.f.service.writers[0].submit(job).unwrap();
        super::wait(|| ticket.poll().is_some());
        l.f.service.tick(Instant::now());
    };
    write("another".into());
    assert!(line.open());
    write(squeal_store::layout::worktree_id_of_real_path(root));
    assert!(!line.open());
}
