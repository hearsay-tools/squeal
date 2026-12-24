//! 032-595: a session starts while another process writes to the store of a
//! daemon that serves already. The worktree is registered without another hook.
use super::busy_store::{Writing, owner};
use super::*;
use squeal_daemon::launch::{self, Registration};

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
    match launch::registration_state(&stats, &owner.incarnation, &r.id) {
        Ok(Registration::Active(id)) => Some(id),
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
    drop(writing);
    registered(&r);
    // Only the worktree: its next hook registers the session.
    assert_eq!(sessions(&r), [""; 0]);
    r.hook("PostToolUse");
    assert_eq!(sessions(&r), ["s"]);
}

/// Nothing of the first session comes back later, over none or a newer one.
#[test]
fn a_late_registration_brings_no_session_back() {
    for newer in [false, true] {
        let r = served_elsewhere();
        let writing = Writing::to(&r, "store.sqlite");
        r.hook_of("old", "SessionStart");
        r.hook_of("old", "SessionEnd");
        drop(writing);
        if newer {
            r.hook_of("new", "SessionStart");
        }
        let id = registered(&r);
        // Longer than a hook and its writes live.
        std::thread::sleep(Duration::from_secs(3));
        let now: &[&str] = if newer { &["new"] } else { &[] };
        assert_eq!(sessions(&r), now);
        assert_eq!(registration(&r), Some(id));
    }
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
