//! 032-662: more news than one hook can read in its time. It tells a part, and
//! the next hooks the rest. Counted in files, never in milliseconds.
use super::settling::tree::*;
use super::told::all;
use super::*;
use crate::test_news::cache::{FETCHED, PART};

/// `t.batch`, with the files that one hook may read lowered to two, and the
/// most that it did read in one go.
fn batch(f: &Fixture, t: &Tree) -> String {
    PART.set(2);
    FETCHED.take();
    let text = t.batch(f).unwrap().unwrap_or_default();
    PART.take();
    text
}

/// The files of a message, which names each with its project.
fn named(text: &str) -> Vec<&'static str> {
    let entry = |name: &&str| text.contains(&format!("[app] {name}"));
    FILES.into_iter().filter(entry).collect()
}

/// One message: it names two files and counts the other two.
fn one_message(f: &Fixture, t: &Tree, change: &str, now: &str) {
    let text = batch(f, t);
    assert!(text.contains(change), "{text}");
    assert_eq!(named(&text), FILES[..2], "{text}");
    let rest = format!("2 more test files with recorded changes, 2 more checks {now}.");
    assert!(text.contains(&rest), "{text}");
    assert!(FETCHED.take() <= 3 * 2, "a hook reads a part alone");
}

/// What a message counts is told, as its named files are: the next hooks are
/// silent, and only a change of it is news again.
#[test]
#[ignore = "requires paired Node executables"]
fn more_news_than_a_hook_can_read_is_named_in_part_and_counted() {
    let (f, t) = start(peer_config());
    all(&f, &t, &FILES, false, "listed");
    t.silent(&f);
    for round in ["once", "twice"] {
        all(&f, &t, &FILES, true, &format!("broken {round}"));
        one_message(&f, &t, FAILED, "failing");
        assert_eq!(batch(&f, &t), "", "{round}");
        t.silent(&f);
        all(&f, &t, &FILES, false, &format!("fixed {round}"));
        one_message(&f, &t, FIXED, "passing again");
        assert_eq!(batch(&f, &t), "", "{round}");
        t.silent(&f);
    }
}

/// The files that were only counted are named when they alone are fixed, and
/// when they then break again.
#[test]
#[ignore = "requires paired Node executables"]
fn counted_files_are_news_again_when_they_change() {
    let (f, t) = start(peer_config());
    all(&f, &t, &FILES, false, "listed");
    t.silent(&f);
    all(&f, &t, &FILES, true, "broken");
    one_message(&f, &t, FAILED, "failing");
    for (fail, change) in [(false, FIXED), (true, FAILED)] {
        all(&f, &t, &FILES[2..], fail, change);
        let text = told(t.batch(&f), change, FILES[2]);
        assert_eq!(named(&text), FILES[2..], "{text}");
        t.silent(&f);
    }
}
