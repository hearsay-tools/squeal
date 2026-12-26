//! 032-613: a run from before a link was there read a file by a name that goes
//! through the link now. Then the key has the link and the real file.
use super::*;
use std::{fs, os::unix::fs::symlink};

fn link(t: &Fixture, to: &str) {
    let link = t.env.root().join("link");
    let _ = fs::remove_file(&link);
    symlink(to, link).unwrap();
}

#[test]
fn a_name_behind_a_link_in_the_project_is_the_link_and_the_file_there() {
    let mut t = Fixture::new();
    t.add("a", &[]);
    let read = array!["link/on/x.js"];
    let row = object! {
        "testFile"=>file("a").json(), "paths"=>read.clone(), "modules"=>read,
        "directories"=>array![]
    };
    let report = object! {"observed"=>array![row]};
    t.keying.learn(&mut t.ledger, &report).unwrap();
    for dir in ["one", "two", "far"] {
        t.write(&format!("{dir}/x.js"), "1");
    }
    symlink("../far", t.env.root().join("one/on")).unwrap();
    symlink("../two", t.env.root().join("two/on")).unwrap();
    t.pass();
    let without = t.index();
    link(&t, "one");
    t.pass();
    let index = t.index();
    let key = index.get(&t.ledger, &file("a")).unwrap();
    assert!(key.outside.is_none() && key.view.is_some());
    let names = key.closure_paths(&t.ledger).unwrap();
    let led = ["a", "a/link:link/", "a/link:one/on/"];
    assert_eq!(names[..3], led);
    assert_eq!(names[3..], ["far/x.js", "link", "one/on"]);
    // A run reports the name that it asked for.
    assert!(key.inputs.contains(&t.id("link/on/x.js")));
    let mut keys = vec![t.key(&without, "a").to_owned(), key.key.clone()];
    t.write("far/x.js", "2");
    t.pass();
    let next = t.index();
    keys.push(t.key(&next, "a").into());
    link(&t, "two");
    t.pass();
    let next = t.index();
    keys.push(t.key(&next, "a").into());
    t.write("two/x.js", "2");
    t.pass();
    let next = t.index();
    keys.push(t.key(&next, "a").into());
    let all: std::collections::BTreeSet<_> = keys.iter().collect();
    assert_eq!(all.len(), keys.len(), "{keys:?}");
}

/// A file outside is in no key, so the key of `a` once its import was found
/// must not be the one of the run that did not find it.
#[test]
fn a_name_that_was_missing_is_in_the_key_beside_a_link_that_leads_outside() {
    let mut t = Fixture::new();
    let out = t.env.root().with_extension("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(out.join("x.js"), "1").unwrap();
    t.add("a", &["link/x.js"]);
    t.add("gone", &["link/gone.js"]);
    t.add("plain", &["never"]);
    let to = out.to_str().unwrap().to_owned();
    link(&t, &to);
    t.pass();
    let index = t.index();
    // Also for a file that can come there.
    for (test, name) in [("a", "x"), ("gone", "gone")] {
        let key = index.get(&t.ledger, &file(test)).unwrap();
        let why = key.outside.as_deref().unwrap();
        assert!(why.starts_with(&format!(
            "it imports link/{name}.js, a file behind the link"
        )));
        assert!(key.view.is_none());
    }
    let plain = index.get(&t.ledger, &file("plain")).unwrap();
    assert!(plain.outside.is_none() && plain.view.is_some());

    fs::remove_file(t.env.root().join("link")).unwrap();
    t.pass();
    let index = t.index();
    let missed = index.get(&t.ledger, &file("a")).unwrap();
    assert!(missed.outside.is_none());
    let missed = missed.key.clone();
    let same = t.key(&index, "plain").to_owned();
    t.closures[0].paths.clear();
    link(&t, &to);
    t.pass();
    let index = t.index();
    assert_ne!(t.key(&index, "a"), missed);
    assert_eq!(t.key(&index, "plain"), same);
    fs::remove_dir_all(out).unwrap();
}
