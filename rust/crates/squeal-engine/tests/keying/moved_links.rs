//! 032-1005. A runner names a module by its real path. A link of the project
//! that led there is an input too: it can lead to another file later.
use super::*;
use std::{fs, os::unix::fs::symlink};

fn lead(t: &Fixture, link: &str, to: &str) {
    let link = t.env.root().join(link);
    let _ = fs::remove_file(&link);
    symlink(to, link).unwrap();
}

/// `a` loaded a file of `real/v1`, and `b` one that no link leads to.
fn tree() -> Fixture {
    let mut t = Fixture::new();
    t.write("real/v1/x.js", "1");
    t.write("real/v2/x.js", "2");
    t.write("other/x.js", "3");
    t.write("deep/file", "4");
    t.add("a", &["real/v1/x.js"]);
    t.add("b", &["other/x.js"]);
    t
}

#[test]
fn a_link_that_leads_to_a_loaded_file_is_an_input_of_its_test_alone() {
    let mut t = tree();
    t.pass();
    let without = t.index();
    lead(&t, "deep/current", "../real/v1");
    // It leads to the first link, and so to the file.
    lead(&t, "way", "deep");
    lead(&t, "aside", "real/v2");
    t.pass();
    let index = t.index();
    assert_ne!(t.key(&without, "a"), t.key(&index, "a"));
    assert_eq!(t.key(&without, "b"), t.key(&index, "b"));
    let inputs = &index.get(&t.ledger, &file("a")).unwrap().inputs;
    for (link, expected) in [("deep/current", true), ("way", true), ("aside", false)] {
        assert_eq!(inputs.contains(&t.id(link)), expected, "{link}");
    }
    for (link, to) in [("deep/current", "../real/v2"), ("way", "real/v2")] {
        lead(&t, link, to);
        let pass = t.stage();
        assert_eq!(
            index.impact(&t.ledger, &pass).unwrap().affected,
            [file("a")],
            "{link}"
        );
        t.accept(pass);
        let moved = t.index();
        assert_ne!(t.key(&index, "a"), t.key(&moved, "a"), "{link}");
        assert_eq!(t.key(&index, "b"), t.key(&moved, "b"), "{link}");
        lead(&t, link, if link == "way" { "deep" } else { "../real/v1" });
        t.pass();
    }
}

/// The version before gave `a` the key of `without`, with the link there too.
#[test]
fn a_test_whose_link_is_gone_or_leads_elsewhere_has_a_key_of_its_own() {
    let mut t = tree();
    t.pass();
    let without = t.index();
    lead(&t, "link", "real/v1");
    t.pass();
    let index = t.index();
    let mut keys = vec![t.key(&without, "a").to_owned(), t.key(&index, "a").into()];
    lead(&t, "link", "real/v2");
    t.pass();
    let index = t.index();
    keys.push(t.key(&index, "a").into());
    fs::remove_file(t.env.root().join("link")).unwrap();
    t.pass();
    let index = t.index();
    keys.push(t.key(&index, "a").into());
    let all: std::collections::BTreeSet<_> = keys.iter().collect();
    assert_eq!(all.len(), keys.len(), "{keys:?}");
    assert_eq!(t.key(&without, "b"), t.key(&index, "b"));
    // The store keeps it for the next daemon.
    let delta = t.keying.listing_delta(&t.ledger).unwrap();
    assert_eq!(delta, [(file("a"), vec!["a/link:link/".into()])]);
}

/// The runner resolves its imports again for an added path only.
#[test]
fn a_link_that_moves_or_becomes_a_file_is_told_as_added() {
    use squeal_wire::runner::Change;
    let mut t = tree();
    lead(&t, "x.js", "real/v1/x.js");
    t.pass();
    let index = t.index();
    let told = |t: &mut Fixture| {
        let pass = t.stage();
        let mut impact = index.impact(&t.ledger, &pass).unwrap();
        t.accept(pass);
        let one = impact.invalidations.pop().unwrap();
        assert!(impact.invalidations.is_empty() && one.path == "x.js");
        one.kind
    };
    lead(&t, "x.js", "real/v2/x.js");
    assert_eq!(told(&mut t), Change::Add);
    t.write("new", "5");
    fs::rename(t.env.root().join("new"), t.env.root().join("x.js")).unwrap();
    assert_eq!(told(&mut t), Change::Add);
    t.write("x.js", "6");
    assert_eq!(told(&mut t), Change::Change);
    fs::remove_file(t.env.root().join("x.js")).unwrap();
    lead(&t, "x.js", "real/v1/x.js");
    assert_eq!(told(&mut t), Change::Add);
}
