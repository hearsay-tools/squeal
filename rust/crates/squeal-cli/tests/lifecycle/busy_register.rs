//! 032-595: a session starts while another process writes to the store of a
//! daemon that serves already. The worktree is registered without another hook.
use super::busy_store::{Writing, owner};
use super::*;
use squeal_daemon::launch::{self, Registration, Target};

/// A daemon serves a linked worktree. `r` itself is not registered.
fn served_elsewhere() -> Repo {
    let r = Repo::new();
    r.git(&["add", "."]);
    r.git(&[
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@example.com",
        "commit",
        "-qm",
        "init",
    ]);
    r.git(&["worktree", "add", "--detach", "-q", "../sibling", "HEAD"]);
    r.run(&["start", "../sibling"], 0);
    assert_eq!(registration(&r), None);
    r
}
fn registration(r: &Repo) -> Option<String> {
    let end = Instant::now() + Duration::from_secs(5);
    let (s, owner) = (r.layout().unwrap(), owner(r).unwrap());
    let stats = socket::call(&s, &owner, &Request::Stats, end)
        .unwrap()
        .unwrap();
    match launch::target_state(&stats, &owner.incarnation, &r.id).unwrap() {
        Target::Settled(Registration::Active(id)) => Some(id),
        _ => None,
    }
}
fn registered(r: &Repo) -> String {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(id) = registration(r) {
            return id;
        }
        assert!(Instant::now() < end, "the worktree is not registered");
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn sessions(r: &Repo) -> Vec<String> {
    let db = r.db();
    let mut rows = db
        .prepare("SELECT session_id FROM consumers WHERE worktree_id=? ORDER BY 1")
        .unwrap();
    let rows = rows.query_map([&r.id], |row| row.get(0)).unwrap();
    rows.map(Result::unwrap).collect()
}

#[test]
fn a_session_that_starts_beside_a_short_write_registers_its_worktree() {
    let r = served_elsewhere();
    Writing::to(&r, "store.sqlite").a_moment(|| r.hook("SessionStart"));
    registered(&r);
}

/// The write outlasts the hook, which has no second try.
#[test]
fn a_session_that_starts_beside_a_long_write_registers_its_worktree() {
    let r = served_elsewhere();
    let writing = Writing::to(&r, "store.sqlite");
    r.hook("SessionStart");
    // Meanwhile already.
    let id = registered(&r);
    drop(writing);
    // Only the worktree: its next hook registers the session.
    assert_eq!(sessions(&r), [""; 0]);
    r.hook("PostToolUse");
    assert_eq!(registration(&r), Some(id));
    assert_eq!(sessions(&r), ["s"]);
}

/// The first session ended, or a newer one took its place, before the write
/// ended. The late registration is the worktree's, once, and no session's.
#[test]
fn a_late_registration_brings_no_session_back() {
    for next in ["SessionEnd", "SessionStart"] {
        let r = served_elsewhere();
        let writing = Writing::to(&r, "store.sqlite");
        r.hook_of("old", "SessionStart");
        let id = registered(&r);
        let session = if next == "SessionEnd" { "old" } else { "new" };
        r.hook_of(session, next);
        drop(writing);
        assert!(!sessions(&r).contains(&"old".into()), "{next}");
        r.hook_of("new", "PostToolUse");
        // Longer than a hook and its writes live.
        std::thread::sleep(Duration::from_secs(3));
        assert_eq!(sessions(&r), ["new"], "{next}");
        assert_eq!(registration(&r), Some(id));
    }
}

/// The end comes while the start still tries to store the session.
#[test]
fn a_session_that_ends_while_its_start_waits_is_not_left_registered() {
    let r = served_elsewhere();
    let writing = Writing::to(&r, "store.sqlite");
    std::thread::scope(|scope| {
        scope.spawn(|| r.hook("SessionStart"));
        std::thread::sleep(Duration::from_millis(600));
        scope.spawn(|| r.hook("SessionEnd"));
        std::thread::sleep(Duration::from_millis(400));
        drop(writing);
    });
    registered(&r);
    assert_eq!(sessions(&r), [""; 0]);
}

#[test]
fn a_worktree_that_is_held_stopped_stays_so_beside_a_write() {
    let r = served_elsewhere();
    r.run(&["stop", "--until-start"], 0);
    let writing = Writing::to(&r, "store.sqlite");
    r.hook("SessionStart");
    drop(writing);
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(registration(&r), None);
}
