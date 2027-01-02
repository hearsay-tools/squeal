//! 032-546. A read that a run reported can carry a name no closure can hold,
//! or lie where the ledger does not look. The store keeps such names for every
//! worktree, so one of them must never stop a listing.
use super::*;
use squeal_engine::keying::{FileKey, Index};
use std::fs;

fn learn(t: &mut Fixture, paths: &[&str], directories: &[&str]) {
    let row = object! {
        "testFile"=>file("a").json(), "paths"=>paths.to_vec(), "directories"=>directories.to_vec()
    };
    t.keying
        .learn(&mut t.ledger, &object! {"observed"=>array![row]})
        .unwrap();
}
fn pair() -> (Fixture, Index) {
    let mut t = Fixture::new();
    t.add("a", &[]);
    t.add("b", &[]);
    t.pass();
    let index = t.index();
    (t, index)
}
fn row<'a>(t: &Fixture, index: &'a Index) -> &'a FileKey {
    index.get(&t.ledger, &file("a")).unwrap()
}
/// Its key matches no saved result, and no run of it can be accepted.
fn never_reused(t: &Fixture, index: &Index, read: &str) {
    let key = row(t, index);
    assert_eq!(key.view, None, "{read}");
    let id = t.ledger.paths().lookup(read.as_bytes());
    assert!(id.is_none_or(|id| !key.inputs.contains(&id)), "{read}");
}

#[test]
fn a_read_no_closure_can_hold_is_named_in_the_key_instead() {
    const FAKED: &str = "C:\\Users\\dev\\repo \"quoted\" $&\nfolder/.skills.json";
    let (mut t, before) = pair();
    learn(&mut t, &["\\home\\cache", FAKED, "C:/abs", "later"], &[]);
    let after = t.index();
    let key = row(&t, &after);
    // The encoding of src/core/scheduler/refused-observed.ts.
    let refused = array!["C:/abs", FAKED, "\\home\\cache"];
    assert_eq!(
        key.runtime,
        squeal_json::to_string(&array!["squeal-refused-observed/1", refused, ""])
    );
    // A pass from before the read was known does not count.
    assert_ne!(t.key(&before, "a"), t.key(&after, "a"));
    assert_eq!(t.key(&before, "b"), t.key(&after, "b"));
    // They stay inputs: a run that reads them is covered, and their creation
    // is an edit of this test.
    assert!(key.view.is_some());
    for name in [FAKED, "C:/abs", "\\home\\cache", "later"] {
        assert!(key.inputs.contains(&t.id(name)), "{name:?}");
    }
    t.write("\\home\\cache", "here");
    let made = t.stage();
    assert_eq!(
        after.impact(&t.ledger, &made).unwrap().affected,
        [file("a")]
    );
    t.accept(made);
    let made = t.index();
    never_reused(&t, &made, "\\home\\cache");
    assert_ne!(t.key(&after, "a"), t.key(&made, "a"));
    assert_eq!(t.key(&after, "b"), t.key(&made, "b"));
}

/// 032-609. Vitest looks for `__mocks__` before it mocks a package itself.
#[test]
fn a_directory_where_a_read_found_nothing_moves_its_key() {
    for made in ["found/file", "kept/ignored/file", "empty/"] {
        let read = made.rsplit_once('/').unwrap().0;
        let (mut t, _) = pair();
        t.write(".gitignore", "kept/\n");
        learn(&mut t, &[read], &[]);
        t.pass();
        let absent = t.index();
        let epoch = t.ledger.epoch();
        fs::create_dir_all(t.env.root().join(read)).unwrap();
        if !made.ends_with('/') {
            t.write(made, "new");
        }
        let pass = t.stage();
        let affected = absent.impact(&t.ledger, &pass).unwrap().affected;
        assert_eq!(affected, [file("a")], "{made}");
        t.accept(pass);
        // What ran meanwhile may have seen either.
        assert!(t.ledger.moved_at(t.id(read)).unwrap() > epoch, "{made}");
        let present = t.index();
        assert_ne!(t.key(&absent, "a"), t.key(&present, "a"), "{made}");
        assert_eq!(t.key(&absent, "b"), t.key(&present, "b"), "{made}");
        // No hash of a file says it, so no record of a walk may match it.
        assert_eq!(row(&t, &present).view, None, "{made}");
        t.pass();
        let still = t.index();
        assert_eq!(t.key(&present, "a"), t.key(&still, "a"), "{made}");
        fs::remove_dir_all(t.env.root().join(read)).unwrap();
        t.pass();
        let gone = t.index();
        assert_eq!(t.key(&absent, "a"), t.key(&gone, "a"), "{made}");
    }
}

/// 032-1418. The record had names below the folder, and has the folder instead.
/// "It is there" can be the key of a result that rests on one of the names. It
/// does not matter whether a run or the import walk names the folder.
#[test]
fn what_comes_where_names_were_dropped_has_a_key_that_no_result_had() {
    for (made, walked) in [
        ("found/file", false),
        ("found/file", true),
        ("empty/", false),
        ("found", false),
        ("found", true),
    ] {
        let case = format!("{made}, walked: {walked}");
        let read = made.split('/').next().unwrap();
        let mut t = Fixture::new();
        t.add("a", if walked { &["found"] } else { &[] });
        t.add("b", &[]);
        t.pass();
        t.index();
        if !walked {
            learn(&mut t, &[read], &[]);
        }
        t.pass();
        let absent = t.index();
        let path = t.env.root().join(read);
        if made.contains('/') {
            fs::create_dir_all(&path).unwrap();
        }
        if !made.ends_with('/') {
            t.write(made, "new");
        }
        t.pass();
        let before = t.index();
        assert_ne!(t.key(&absent, "a"), t.key(&before, "a"), "{case}");
        let stand_ins = object! {"standIns"=>array![read, "other"]};
        t.keying.learn(&mut t.ledger, &stand_ins).unwrap();
        let after = t.index();
        assert_ne!(t.key(&before, "a"), t.key(&after, "a"), "{case}");
        assert_eq!(t.key(&before, "b"), t.key(&after, "b"), "{case}");
        t.pass();
        let still = t.index();
        assert_eq!(t.key(&after, "a"), t.key(&still, "a"), "{case}");
        match path.is_dir() {
            true => fs::remove_dir_all(path).unwrap(),
            false => fs::remove_file(path).unwrap(),
        }
        t.pass();
        let gone = t.index();
        assert_eq!(t.key(&absent, "a"), t.key(&gone, "a"), "{case}");
    }
}

#[test]
fn a_read_with_no_proof_yet_is_only_withheld_until_the_next_pass() {
    let (mut t, before) = pair();
    learn(&mut t, &["late"], &[]);
    t.index();
    t.write("late", "made after the pass");
    let early = t.refresh().unwrap().unwrap();
    never_reused(&t, &early, "late");
    t.pass();
    let index = t.index();
    assert!(row(&t, &index).inputs.contains(&t.id("late")));
    assert_eq!(t.key(&before, "b"), t.key(&index, "b"));
}

#[test]
fn a_read_that_names_nothing_in_the_worktree_is_named_in_the_key_too() {
    let (mut t, before) = pair();
    learn(&mut t, &["../out", "/abs", "", "a//b"], &[]);
    let after = t.index();
    assert_eq!(
        row(&t, &after).runtime,
        r#"["squeal-refused-observed/1",["","../out","/abs","a//b"],""]"#
    );
    assert_ne!(t.key(&before, "a"), t.key(&after, "a"));
    assert_eq!(t.key(&before, "b"), t.key(&after, "b"));
}

/// Git does not describe a nested repository, so its files are exact inputs
/// (032-880). What is in its own `.git` is not looked at.
#[test]
fn a_read_in_another_checkout_is_an_input_by_its_content() {
    for (read, directory) in [
        ("nest/.git/commondir", false),
        ("nest/file", false),
        ("nest/sub", true),
    ] {
        let (mut t, before) = pair();
        let one = [read];
        let (paths, directories) = if directory {
            (&[][..], &one[..])
        } else {
            (&one[..], &[][..])
        };
        learn(&mut t, paths, directories);
        let absent = t.index();
        if !directory {
            assert_eq!(t.key(&before, "a"), t.key(&absent, "a"), "{read}");
            assert!(row(&t, &absent).inputs.contains(&t.id(read)), "{read}");
        }
        let mut keys = vec![t.key(&absent, "a").to_owned()];
        // The second time only what is in the file changes.
        for (text, other) in [("x", "one"), ("y", "one"), ("y", "two")] {
            t.write("nest/.git/commondir", text);
            t.write("nest/file", text);
            t.write(&format!("nest/sub/{other}"), "x");
            t.pass();
            let present = t.index();
            assert_eq!(t.key(&before, "b"), t.key(&present, "b"), "{read}");
            if read.contains(".git/") {
                never_reused(&t, &present, read);
                assert_ne!(t.key(&absent, "a"), t.key(&present, "a"), "{read}");
                continue;
            }
            assert!(row(&t, &present).view.is_some(), "{read}");
            keys.push(t.key(&present, "a").to_owned());
        }
        keys.dedup();
        let moves = match read {
            "nest/file" | "nest/sub" => 3,
            _ => 1,
        };
        assert_eq!(keys.len(), moves, "{read}: {keys:?}");
    }
}

/// 032-880. A runner names a module by its real path. Behind a link of the
/// project nothing tells of an edit there, so its test keeps no result. In a
/// project without such a link the same file costs nothing.
#[test]
fn a_module_behind_a_link_that_leads_outside_keeps_no_result() {
    let load = |t: &mut Fixture, path: &std::path::Path| {
        let outside = array![path.to_str().unwrap()];
        let row = object! {
            "testFile"=>file("a").json(), "paths"=>array![], "directories"=>array![], "outside"=>outside
        };
        let report = object! {"observed"=>array![row]};
        t.keying.learn(&mut t.ledger, &report).unwrap();
    };
    let (mut t, before) = pair();
    let root = fs::canonicalize(t.env.root()).unwrap();
    let place = root.with_extension("outside");
    for dir in ["out", "else", "linked"] {
        fs::create_dir_all(place.join(dir)).unwrap();
        fs::write(place.join(dir).join("x.js"), "1").unwrap();
    }
    fs::write(place.join("linked/package.json"), r#"{"name":"linked"}"#).unwrap();
    load(&mut t, &place.join("out/x.js"));
    let plain = t.index();
    assert_eq!(t.key(&before, "a"), t.key(&plain, "a"));
    std::os::unix::fs::symlink(place.join("out"), t.env.root().join("sub")).unwrap();
    t.pass();
    let index = t.index();
    let why = row(&t, &index).outside.as_deref().unwrap();
    assert!(
        why.ends_with("/out/x.js, a file behind the link sub"),
        "{why}"
    );
    assert_eq!(row(&t, &index).view, None);
    let other = index.get(&t.ledger, &file("b")).unwrap();
    assert!(other.outside.is_none() && other.view.is_some());
    // Another link can lead on from there, which no list of the project names.
    drop(t);
    let (mut t, _) = pair();
    std::os::unix::fs::symlink(place.join("out"), t.env.root().join("sub")).unwrap();
    let modules = t.env.root().join("node_modules");
    fs::create_dir(&modules).unwrap();
    std::os::unix::fs::symlink(place.join("linked"), modules.join("linked")).unwrap();
    t.pass();
    load(&mut t, &place.join("linked/x.js"));
    // Runners name the real path, and /var is a link on macOS.
    let tmp = std::env::temp_dir().canonicalize().unwrap();
    load(&mut t, &tmp.join("made-by-the-test.js"));
    let index = t.index();
    assert_eq!(row(&t, &index).outside, None);
    load(&mut t, &place.join("else/x.js"));
    let index = t.index();
    let why = row(&t, &index).outside.as_deref().unwrap();
    assert!(
        why.ends_with("/else/x.js, a file outside the project"),
        "{why}"
    );
    fs::remove_dir_all(place).unwrap();
}

/// 032-880. A result from before that row can rest on a file in such a place
/// that its run did not name, so these projects run each test once more. No
/// other project may lose a key.
#[test]
fn only_a_checkout_or_a_link_that_leads_outside_marks_the_keys_and_once() {
    use std::os::unix::fs::symlink;
    let git = |t: &Fixture, dir: &str| {
        t.write(&format!("{dir}/file"), dir);
        t.write(&format!("{dir}/.git/HEAD"), "ref: refs/heads/main\n");
        fs::create_dir_all(t.env.root().join(dir).join(".git/objects")).unwrap();
        fs::create_dir_all(t.env.root().join(dir).join(".git/refs")).unwrap();
    };
    let (mut t, before) = pair();
    let same = |t: &mut Fixture, index: &Index| {
        t.pass();
        let now = t.index();
        let same = ["a", "b"].map(|test| t.key(index, test) == t.key(&now, test));
        assert_eq!(same[0], same[1]);
        same[0]
    };
    git(&t, "node_modules/dependency");
    t.write("in/x", "1");
    symlink("in", t.env.root().join("inside")).unwrap();
    symlink("nowhere", t.env.root().join("broken")).unwrap();
    t.write("tree/.git", "gitdir: /elsewhere/.git/worktrees/tree\n");
    assert!(same(&mut t, &before));
    git(&t, "nest");
    assert!(!same(&mut t, &before));
    let marked = t.index();
    git(&t, "second");
    assert!(same(&mut t, &marked));
    for dir in ["nest", "second"] {
        fs::remove_dir_all(t.env.root().join(dir)).unwrap();
    }
    assert!(same(&mut t, &marked));
    let marked = t.key(&marked, "a");
    drop(t);
    let (mut t, before) = pair();
    symlink("/", t.env.root().join("sub")).unwrap();
    assert!(!same(&mut t, &before));
    let linked = t.index();
    assert_eq!(marked, t.key(&linked, "a"));
}
