//! 032-625: a test that became UNKNOWN is told once, with the proof of the
//! disk. A hook that cannot get that proof in time costs the next ones nothing,
//! and no other news waits for it.
use super::late::{flush, other};
use super::settling::tree::*;
use super::told::{all, fails};
use super::*;
use crate::hook_read::ASKED;
use squeal_store::repos::TestFileRef;
use std::{os::unix::fs::PermissionsExt, path::PathBuf};

pub(super) const B: &str = "b.test.mjs";
pub(super) const C: &str = "c.test.mjs";
const UNKNOWN: &str = "PASS -> UNKNOWN";
const LIMIT: Duration = Duration::from_millis(1800);

/// Its git, which takes long or hangs where a file says so.
pub(super) struct Git(PathBuf);

impl Git {
    pub(super) fn file(&self, suffix: &str) -> PathBuf {
        let mut path = self.0.clone().into_os_string();
        path.push(suffix);
        path.into()
    }
    pub(super) fn set(&self, suffix: &str, on: bool) {
        if on {
            fs::write(self.file(suffix), "").unwrap();
        } else {
            fs::remove_file(self.file(suffix)).unwrap();
        }
    }
}

/// All pass, and `t` has heard of `b` and `c`.
pub(super) fn begun() -> (Fixture, Tree, Git) {
    let mut git = PathBuf::new();
    let (f, t) = start_with(peer_config(), &["app"], |s| {
        git = s.root.parent().unwrap().join("git");
        s.git = git.clone();
        fs::write(&git, super::reread::GIT).unwrap();
        fs::set_permissions(&git, fs::Permissions::from_mode(0o700)).unwrap();
    });
    all(&f, &t, &[B, C], false, "listed");
    t.silent(&f);
    flush(&f, &t);
    (f, t, Git(git))
}

/// The process of `b` crashes, in a run that no edit asked for.
fn crash(f: &Fixture, t: &Tree) {
    fs::write(t.home.join("crashes"), B).unwrap();
    again(f, t, B);
    outcome(f, t, B, "unknown");
}

fn repair(f: &Fixture, t: &Tree) {
    fs::write(t.home.join("crashes"), "").unwrap();
    again(f, t, B);
    outcome(f, t, B, "pass");
}

/// Until `name` has this result and nothing runs.
fn outcome(f: &Fixture, t: &Tree, name: &str, outcome: &str) {
    wait(|| {
        let v = t.status(f);
        let rows = v["files"].as_array().unwrap();
        let row = rows.iter().find(|r| r["path"] == name).unwrap();
        v["observation"]["running"].as_bool() == Some(false)
            && looked_again(&v)
            && row["known"][outcome].as_i64() >= Some(1)
    });
}

pub(super) fn engine(f: &Fixture, t: &Tree) -> crate::registration::Handle {
    let mut registry = f.service.registry.lock().unwrap();
    let active = registry.active(&t.root, &t.id, end()).unwrap();
    active.handle.clone()
}

fn unpause(f: &Fixture, t: &Tree) {
    engine(f, t).unpause(&format!("{}\nmain", t.session));
}

/// A hook of `t` finds no proof in its time, and the engine works again.
fn in_vain(f: &Fixture, t: &Tree, git: &Git) {
    git.set(".stuck", true);
    assert_eq!(t.batch(f), Ok(None));
    works(f, t, git);
}

fn works(f: &Fixture, t: &Tree, git: &Git) {
    git.set(".stuck", false);
    wait(|| engine(f, t).fresh(end()).is_ok());
}

/// Busy for a moment after that.
pub(super) fn again(f: &Fixture, t: &Tree, name: &str) {
    wait(|| {
        let force = Request::Explicit {
            root: t.root.clone(),
            registration: t.id.clone(),
            action: crate::socket::Explicit::Force(vec![TestFileRef::new("app", name)]),
        };
        match f.service.dispatch(force, end()) {
            Err(Refusal::Busy) => false,
            reply => reply.is_ok() || panic!("{:?}", reply.err()),
        }
    });
}

/// The next hook of `t` is silent and asks no engine.
#[track_caller]
fn at_once(f: &Fixture, t: &Tree) {
    let before = ASKED.get();
    assert_eq!((t.batch(f), ASKED.get() - before), (Ok(None), 0));
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_unknown_beside_a_slow_comparison_is_told_once() {
    let (f, t, git) = begun();
    crash(&f, &t);
    git.set(".slow", true);
    // The first may have to measure how long a comparison takes.
    let news = [t.batch(&f), t.batch(&f)];
    let told: Vec<_> = news.into_iter().filter_map(Result::unwrap).collect();
    assert!(told.len() == 1 && told[0].contains(UNKNOWN), "{told:?}");
    at_once(&f, &t);
    git.set(".slow", false);
    repair(&f, &t);
    t.silent(&f);
}

/// The comparison does not end. Its hook ends in time all the same, says
/// nothing and has been heard. The next ones do not try again for a while.
#[test]
#[ignore = "requires paired Node executables"]
fn an_unknown_without_a_proof_costs_one_hook() {
    let (f, t, git) = begun();
    let peer = other(&f, &t);
    peer.silent(&f);
    crash(&f, &t);
    let before = first_pass::marked(&f, &t).2;
    git.set(".stuck", true);
    let began = Instant::now();
    assert_eq!(t.batch(&f), Ok(None));
    assert!(began.elapsed() < LIMIT);
    flush(&f, &t);
    assert!(first_pass::marked(&f, &t).2 > before);
    // A hook that asked would hang, and end after its limit or be cut.
    for _ in 0..3 {
        at_once(&f, &t);
    }
    works(&f, &t, &git);
    at_once(&f, &t);
    // The pause is of one agent.
    told(peer.batch(&f), UNKNOWN, B);
    at_once(&f, &t);
    unpause(&f, &t);
    let text = told(t.batch(&f), UNKNOWN, B);
    assert_eq!(text.matches("[app] b.test.mjs").count(), 1, "{text}");
    at_once(&f, &t);
}

/// The report of a commit is owed as well (032-690). One proof is for both, and
/// a proof that ends too late leaves both.
#[test]
#[ignore = "requires paired Node executables"]
fn an_unknown_beside_an_owed_commit_is_told_with_it() {
    for late in [false, true] {
        let (f, t, git) = begun();
        crash(&f, &t);
        super::busy::write(&f.service.writers[0], super::busy::COMMIT);
        let owed = || {
            let sql = "SELECT count(*) FROM meta WHERE key LIKE 'commit-told:%'";
            let marks = |tx: &rusqlite::Transaction<'_>| tx.query_row(sql, [], |r| r.get(0));
            0 == writer::snapshot::<i64>(&f.service.scratch, StoreKind::Main, marks).unwrap()
        };
        if late {
            in_vain(&f, &t, &git);
            assert!(owed());
            unpause(&f, &t);
        }
        told(t.batch(&f), UNKNOWN, B);
        assert!(!owed());
        t.silent(&f);
    }
}

/// A large store takes long to read. That leaves the comparison less time, but
/// not none.
#[test]
#[ignore = "requires paired Node executables"]
fn an_unknown_is_told_also_after_a_long_read() {
    let (f, t, _git) = begun();
    crash(&f, &t);
    let long = || std::thread::sleep(Duration::from_millis(500));
    crate::hook_read::AFTER_QUIET.set(Some(Box::new(long)));
    told(t.batch(&f), UNKNOWN, B);
    at_once(&f, &t);
}

/// The result moves while the hook reads, as when a crashed file is tried
/// again. The comparison is fast, so the next hook may ask again.
#[test]
#[ignore = "requires paired Node executables"]
fn a_quick_refusal_of_an_unknown_begins_no_pause() {
    let (f, t, _git) = begun();
    crash(&f, &t);
    let writer = f.service.writers[0].clone();
    let sql = "UPDATE main.known_states SET observed_at=observed_at+1 WHERE outcome='unknown'";
    let moved = move || super::busy::write(&writer, sql);
    crate::hook_read::AFTER_QUIET.set(Some(Box::new(moved)));
    let before = ASKED.get();
    assert_eq!(t.batch(&f), Ok(None));
    assert!(ASKED.get() > before);
    assert!(!engine(&f, &t).paused(&format!("{}\nmain", t.session)));
}

/// An engine that lists gives no proof, however long a hook waits. Each hook
/// asks it shortly, and the first one after the listing tells.
#[test]
#[ignore = "requires paired Node executables"]
fn an_unknown_beside_a_listing_waits_for_its_end_only() {
    let (f, t, git) = begun();
    crash(&f, &t);
    // Only a slow comparison begins a pause.
    git.set(".slow", true);
    wait(|| {
        let _ = engine(&f, &t).fresh(end());
        engine(&f, &t).comparison() >= Duration::from_millis(200)
    });
    let listed = t.held("testFiles");
    t.hold("testFiles");
    fs::write(t.root.join("new.test.mjs"), PASS).unwrap();
    wait(|| t.held("testFiles") > listed);
    for _ in 0..2 {
        let before = ASKED.get();
        assert_eq!(t.batch(&f), Ok(None));
        assert!(ASKED.get() > before);
    }
    t.release("testFiles");
    wait(|| t.status(&f)["observation"]["ready"].as_bool() == Some(true));
    told(t.batch(&f), UNKNOWN, B);
}

/// A failure, and then its fix, that come while the hooks do not ask for the
/// UNKNOWN: the next hook tells each.
#[test]
#[ignore = "requires paired Node executables"]
fn other_news_does_not_wait_for_the_pause_of_an_unknown() {
    for stuck in [false, true] {
        let (f, t, git) = begun();
        crash(&f, &t);
        in_vain(&f, &t, &git);
        at_once(&f, &t);
        fails(&t, &[C]);
        again(&f, &t, C);
        t.settled(&f, C, "fail");
        // Beside an engine that does not answer it is told as recorded.
        if stuck {
            git.set(".stuck", true);
        }
        let text = told(t.batch(&f), FAILED, C);
        assert_eq!(text.contains("workspace not confirmed."), stuck, "{text}");
        if stuck {
            works(&f, &t, &git);
            at_once(&f, &t);
        }
        fails(&t, &[]);
        again(&f, &t, C);
        t.settled(&f, C, "pass");
        told(t.batch(&f), FIXED, C);
    }
}

/// Nobody was told of the UNKNOWN, so the pass is no news.
#[test]
#[ignore = "requires paired Node executables"]
fn a_pass_after_an_untold_unknown_is_silent() {
    let (f, t, git) = begun();
    crash(&f, &t);
    in_vain(&f, &t, &git);
    at_once(&f, &t);
    repair(&f, &t);
    for _ in 0..2 {
        at_once(&f, &t);
    }
    unpause(&f, &t);
    at_once(&f, &t);
}

/// The message was offered, so it was no wait in vain. The next hook tells it.
#[test]
#[ignore = "requires paired Node executables"]
fn an_unknown_whose_vote_was_lost_is_told_by_the_next_hook() {
    let (f, t, _git) = begun();
    crash(&f, &t);
    let tool = Event::PostToolBatch { edited: false };
    let mut hook = event(Harness::ClaudeCode, "main", None, tool);
    hook.session = t.session.as_str().into();
    let Reply::Answer {
        report: Some(report),
        ..
    } = t.hook(&f, &hook).unwrap()
    else {
        panic!("expected the news")
    };
    let accepted = false;
    hook.action = Action::Verdict { report, accepted };
    t.hook(&f, &hook).unwrap();
    told(t.batch(&f), UNKNOWN, B);
    at_once(&f, &t);
}
