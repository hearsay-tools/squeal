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

/// Hooks until one is silent: the files of each, which are told once.
fn told_by_each(f: &Fixture, t: &Tree, change: &str) -> Vec<Vec<&'static str>> {
    let mut each = vec![];
    loop {
        let text = batch(f, t);
        if text.is_empty() {
            return each;
        }
        assert!(text.contains(change), "{text}");
        let rest = FILES.len() - each.iter().map(Vec::len).sum::<usize>() - named(&text).len();
        let more = text.contains(&format!("{rest} more test file"));
        assert_eq!(more, rest > 0, "{rest}: {text}");
        assert!(FETCHED.take() <= 3 * 2, "a hook reads a part alone");
        each.push(named(&text));
        assert!(each.len() < 5, "{each:?}");
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn more_failures_and_fixes_than_a_hook_can_read_are_told_in_parts() {
    let (f, t) = start(peer_config());
    all(&f, &t, &FILES, false, "listed");
    t.silent(&f);
    for (fail, change) in [(true, FAILED), (false, FIXED)] {
        all(&f, &t, &FILES, fail, &format!("{change} once"));
        let each = told_by_each(&f, &t, change);
        assert_eq!(each, [FILES[..2].to_vec(), FILES[2..].to_vec()], "{change}");
    }
}

/// A part that is told leaves the other files as they were for a Stop, which
/// has the time to read them all.
#[test]
#[ignore = "requires paired Node executables"]
fn a_part_marks_nothing_else_as_told() {
    let (f, t) = start(peer_config());
    all(&f, &t, &FILES, false, "listed");
    t.silent(&f);
    all(&f, &t, &FILES, true, "broken");
    assert_eq!(named(&batch(&f, &t)), FILES[..2]);
    let rest = told(t.batch(&f), FAILED, FILES[2]);
    assert_eq!(named(&rest), FILES[2..]);
    assert!(!rest.contains("more test file"), "{rest}");
    t.silent(&f);
}
