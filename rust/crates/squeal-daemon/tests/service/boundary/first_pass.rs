//! 032-623: a tool hook that finds only new passes marks them as told by
//! itself. It asks no engine and no disk, so a slow comparison costs it nothing.
//! `b`, `c` and `d` have not run when a session starts.
use super::settling::tree::*;
use super::told::{all, beside_at, fails};
use super::*;

const B: &str = "b.test.mjs";
/// The line of its news. A message also names it for `why`.
const ENTRY_B: &str = "  [app] b.test.mjs";

/// The mark of a session, the newest birth of its worktree, and its contact.
pub(super) fn marked(f: &Fixture, t: &Tree) -> (i64, i64, i64) {
    let key = Key::new(
        &squeal_store::layout::worktree_id_of_real_path(t.root.to_str().unwrap()),
        &t.session,
        "main",
    );
    let key = key.unwrap();
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        let pin = key.resolve(tx)?.unwrap();
        let id = pin.key().identity();
        let born = "SELECT max(id) FROM state_born WHERE worktree_id=?";
        let seen = "SELECT last_seen_at FROM consumers WHERE worktree_id=? AND session_id=? AND agent_id=?";
        Ok((
            pin.told_up_to(tx)?.unwrap(),
            tx.query_row(born, [&id.worktree_id], |r| r.get(0))?,
            tx.query_row(seen, [&id.worktree_id, &id.session_id, &id.agent_id], |r| r.get(0))?,
        ))
    })
    .unwrap()
}

#[track_caller]
fn owes(f: &Fixture, t: &Tree, owes: bool) {
    let (mark, born, _) = marked(f, t);
    assert_eq!(mark < born, owes, "mark {mark}, newest birth {born}");
}

/// A hook that finds the first pass of `b`, with `during` before its write.
#[track_caller]
pub(super) fn quiet(f: &Fixture, t: &Tree, during: impl FnOnce()) {
    owes(f, t, true);
    let (news, looks) = beside_at(f, t, true, during);
    assert_eq!((news, looks), (Ok(None), 0));
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_first_pass_is_marked_without_a_look_at_the_disk() {
    let (f, t) = start(peer_config());
    all(&f, &t, &[B], false, "listed");
    quiet(&f, &t, || ());
    owes(&f, &t, false);
    t.silent(&f);
    // Told as passing, once each way.
    all(&f, &t, &[B], true, "broken");
    told(t.batch(&f), FAILED, ENTRY_B);
    t.silent(&f);
    all(&f, &t, &[B], false, "repaired");
    told(t.batch(&f), FIXED, ENTRY_B);
    t.silent(&f);
}

/// What the hook read is no longer so when it writes. It marks nothing then,
/// but it was there.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_before_the_mark_leaves_the_mark_and_is_told_once() {
    let (f, t) = start(peer_config());
    all(&f, &t, &[B], false, "listed");
    let before = marked(&f, &t);
    quiet(&f, &t, || {
        fails(&t, &[B]);
        t.force(&f, B);
        t.settled(&f, B, "fail");
    });
    let after = marked(&f, &t);
    assert_eq!(before.0, after.0);
    assert!(before.2 < after.2);
    let text = t.batch(&f).unwrap().expect("a failure");
    assert_eq!(text.matches(ENTRY_B).count(), 1, "{text}");
    t.silent(&f);
}

/// The pass is of content that the disk no longer has, and nothing has read the
/// new one yet.
#[test]
#[ignore = "requires paired Node executables"]
fn a_pass_older_than_the_disk_hides_no_failure_of_the_new_content() {
    let (f, t) = start(peer_config());
    all(&f, &t, &[B], false, "listed");
    // The lane lists its files, so this edit is not run before the hook.
    t.hold("run");
    fails(&t, &[B]);
    fs::write(t.root.join(B), format!("{PASS}// broken")).unwrap();
    assert_eq!(t.batch(&f), Ok(None));
    t.release("run");
    t.settled(&f, B, "fail");
    let text = told(t.batch(&f), FAILED, ENTRY_B);
    assert_eq!(text.matches(ENTRY_B).count(), 1, "{text}");
    t.silent(&f);
    owes(&f, &t, false);
}

/// The mark is of one session in one worktree, and results of another worktree
/// do not hold it back.
#[test]
#[ignore = "requires paired Node executables"]
fn a_mark_speaks_for_one_session_in_one_worktree() {
    let (f, t) = start(peer_config());
    let second = t.second(&f);
    let other = Tree {
        root: t.root.clone(),
        home: t.home.clone(),
        id: t.id.clone(),
        session: "other".into(),
    };
    other.introduce(&f);
    all(&f, &t, &[B], false, "listed");
    all(&f, &second, &[B], false, "listed");
    // A hook lives too short for a run of the other worktree beside it. A new
    // time without its run would make these results doubtful.
    let peer = squeal_store::layout::worktree_id_of_real_path(second.root.to_str().unwrap());
    let written = "UPDATE main.known_states SET observed_at=observed_at WHERE worktree_id=?";
    quiet(&f, &t, || {
        let job = Job::journal(peer.clone(), Priority::Edit, move |tx, _| {
            Ok((tx.execute(written, [&peer])?, writer::Effect::Worktree))
        });
        let writer = f.writers.as_ref().unwrap().writer(StoreKind::Main);
        let done = writer.submit(job).unwrap().wait_until(end());
        assert!(matches!(done, writer::Completion::Committed(1..)));
    });
    owes(&f, &t, false);
    owes(&f, &other, true);
    owes(&f, &second, true);
    quiet(&f, &second, || ());
    owes(&f, &other, true);
    all(&f, &t, &[B], true, "broken");
    // The other session never heard of the pass, and hears of the failure.
    for t in [&t, &other] {
        let text = t.batch(&f).unwrap().expect("a failure");
        assert_eq!(text.matches(ENTRY_B).count(), 1, "{text}");
        t.silent(&f);
    }
    second.silent(&f);
    all(&f, &second, &[B], true, "broken");
    told(second.batch(&f), FAILED, ENTRY_B);
    second.silent(&f);
    t.silent(&f);
}

/// Beside a first pass, which alone would be marked in silence.
#[test]
#[ignore = "requires paired Node executables"]
fn a_pass_after_a_told_failure_is_news_and_not_a_mark() {
    let (f, t) = start(peer_config());
    all(&f, &t, &[B], true, "broken");
    let text = t.batch(&f).unwrap().expect("a failure");
    assert!(text.contains(ENTRY_B), "{text}");
    all(&f, &t, &[B, "c.test.mjs"], false, "repaired");
    owes(&f, &t, true);
    let (news, looks) = super::told::beside(&f, &t, || ());
    let text = told(news, FIXED, ENTRY_B);
    assert_eq!(text.matches(ENTRY_B).count(), 1, "{text}");
    // With the proof of the disk, as before.
    assert_eq!(looks, 1);
    t.silent(&f);
    owes(&f, &t, false);
}
