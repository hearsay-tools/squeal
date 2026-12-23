//! 032-530. A recursive read reaches directories no ledger file names. They
//! must key the test, bar a run that overlaps their change, and leave no
//! trace once they are gone.
use super::*;
use squeal_engine::{
    keying::Index,
    outcomes::{Completion, Decision, Outcomes},
    revision::Disk,
};
use squeal_keys::{files::ObjectFormat, volatile::TempRoots};
use std::{fs, os::unix::fs::symlink, path::Path};

fn reads(dir: &str) -> Value {
    object! {"observed"=>array![object!{"testFile"=>file("a").json(),"paths"=>array![],"directories"=>array![dir],"recursive"=>array![dir]}]}
}

/// `dir` holds a file, empty directories and ignored ones. `b` reads nothing.
fn tree(root: &str) -> (Fixture, Index) {
    let mut t = Fixture::new();
    t.add("a", &[]);
    t.add("b", &[]);
    t.write(".gitignore", "cache/\n*.out\n");
    t.write("dir/sub/file", "x");
    t.write("dir/cache/deep/kept", "ignored");
    t.write("dir/only/log.out", "ignored");
    fs::create_dir_all(t.env.root().join("dir/empty")).unwrap();
    fs::create_dir_all(t.env.root().join("dir/nest/in/ner")).unwrap();
    t.keying.learn(&mut t.ledger, &reads(root)).unwrap();
    let index = t.index();
    (t, index)
}

struct Change {
    name: &'static str,
    make: fn(&Path),
    undo: fn(&Path),
}
const fn change(name: &'static str, make: fn(&Path), undo: fn(&Path)) -> Change {
    Change { name, make, undo }
}
fn mkdir(p: impl AsRef<Path>) {
    fs::create_dir(p).unwrap();
}
fn rmdir(p: impl AsRef<Path>) {
    fs::remove_dir(p).unwrap();
}
fn rm(p: impl AsRef<Path>) {
    fs::remove_file(p).unwrap();
}

const CHANGES: &[Change] = &[
    change(
        "directory in an empty one",
        |d| mkdir(d.join("empty/new")),
        |d| rmdir(d.join("empty/new")),
    ),
    change(
        "file in an empty one",
        |d| fs::write(d.join("empty/new"), "").unwrap(),
        |d| rm(d.join("empty/new")),
    ),
    change(
        "ignored file in an empty one",
        |d| fs::write(d.join("empty/new.out"), "").unwrap(),
        |d| rm(d.join("empty/new.out")),
    ),
    change(
        "dangling link in an empty one",
        |d| symlink("nowhere", d.join("empty/new")).unwrap(),
        |d| rm(d.join("empty/new")),
    ),
    change(
        "link to a directory in an empty one",
        |d| symlink("../sub", d.join("empty/new")).unwrap(),
        |d| rm(d.join("empty/new")),
    ),
    change(
        "directory in the innermost of nested empty ones",
        |d| mkdir(d.join("nest/in/ner/new")),
        |d| rmdir(d.join("nest/in/ner/new")),
    ),
    change(
        "directory halfway down nested empty ones",
        |d| mkdir(d.join("nest/in/new")),
        |d| rmdir(d.join("nest/in/new")),
    ),
    change(
        "empty directory beside others",
        |d| mkdir(d.join("beside")),
        |d| rmdir(d.join("beside")),
    ),
    change(
        "empty directory removed",
        |d| rmdir(d.join("empty")),
        |d| mkdir(d.join("empty")),
    ),
    change(
        "innermost empty directory removed",
        |d| rmdir(d.join("nest/in/ner")),
        |d| mkdir(d.join("nest/in/ner")),
    ),
    change(
        "directory beside ignored files only",
        |d| mkdir(d.join("only/new")),
        |d| rmdir(d.join("only/new")),
    ),
    change(
        "ignored file beside ignored files",
        |d| fs::write(d.join("only/new.out"), "").unwrap(),
        |d| rm(d.join("only/new.out")),
    ),
    change(
        "file below an ignored directory",
        |d| fs::write(d.join("cache/deep/new"), "").unwrap(),
        |d| rm(d.join("cache/deep/new")),
    ),
    change(
        "directory below an ignored directory",
        |d| mkdir(d.join("cache/deep/new")),
        |d| rmdir(d.join("cache/deep/new")),
    ),
];

#[test]
fn a_change_in_any_directory_below_a_recursive_read_moves_its_key() {
    for root in ["dir", ""] {
        let (mut t, before) = tree(root);
        let dir = t.env.root().join("dir");
        let mut missed = vec![];
        for c in CHANGES {
            (c.make)(&dir);
            // What a run in flight is told, and what the next key holds.
            let pass = t.stage();
            let barred = before.impact(&t.ledger, &pass).unwrap().listing_readers == [file("a")];
            t.accept(pass);
            let after = t.index();
            assert_eq!(t.key(&before, "b"), t.key(&after, "b"), "{}", c.name);
            if !barred || t.key(&before, "a") == t.key(&after, "a") {
                missed.push(c.name);
            }
            (c.undo)(&dir);
            t.pass();
            // Nothing about it is remembered: the first key is back.
            let undone = t.index();
            assert_eq!(t.key(&before, "a"), t.key(&undone, "a"), "{}", c.name);
        }
        assert!(missed.is_empty(), "root {root:?} missed {missed:?}");
    }
}

/// Two runs with nobody observing in between: a fresh registration keys the
/// changed disk, as after a restart or in another worktree with that tree.
#[test]
fn another_registration_keys_the_same_tree_alike_and_a_changed_one_apart() {
    let (t, first) = tree("dir");
    let key = t.key(&first, "a").to_owned();
    let (same, second) = std::thread::Builder::new()
        .name("second".into())
        .spawn(|| tree("dir"))
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(same.key(&second, "a"), key);
    drop((same, second));
    let (changed, third) = std::thread::Builder::new()
        .name("third".into())
        .spawn(|| {
            let (mut t, _) = tree("dir");
            mkdir(t.env.root().join("dir/empty/new"));
            t.keying = Default::default();
            t.keying.learn(&mut t.ledger, &reads("dir")).unwrap();
            t.pass();
            let index = t.index();
            (t, index)
        })
        .unwrap()
        .join()
        .unwrap();
    assert_ne!(changed.key(&third, "a"), key);
}

fn accepted(t: &mut Fixture, dir: &str) -> Decision {
    let index = t.index();
    let mut outcomes = Outcomes::new("tree", TempRoots::new(&["/tmp"]));
    let f = file("a");
    let selected = index.selection(&t.ledger, &f).unwrap();
    outcomes.start(1, "run", &t.ledger, vec![selected]).unwrap();
    let mut report = object! {
        "end"=>"completed","durationMs"=>1,"failure"=>Value::Null,
        "completedFiles"=>array![f.json()],"fileErrors"=>array![],
        "results"=>array![object!{"check"=>object!{"kind"=>"test","project"=>"app","testPath"=>"a","fullName"=>"reads"},"outcome"=>"pass","durationMs"=>1,"errors"=>array![],"location"=>Value::Null}]
    };
    if let (Value::Object(report), Value::Object(seen)) = (&mut report, reads(dir)) {
        report.insert("observed", seen.get("observed").unwrap().clone());
    }
    t.pass();
    let after = t.index();
    let mut disk = Disk::new(t.env.root(), ObjectFormat::Sha1, || 1234).unwrap();
    outcomes
        .finish(
            1,
            Completion::Report(&report),
            &t.ledger,
            &mut disk,
            1234,
            |r| after.current(&t.ledger, r),
        )
        .unwrap()
        .files[0]
        .decision
}

#[test]
fn a_tree_with_empty_and_ignored_directories_is_saved() {
    for root in ["dir", "dir/empty", "missing"] {
        let (mut t, _) = tree(root);
        t.write("node_modules/p/index.js", "installed");
        // Neither leads to a directory, so Node does not list through them.
        symlink("nowhere", t.env.root().join("dir/dangling")).unwrap();
        symlink("sub/file", t.env.root().join("dir/link")).unwrap();
        t.pass();
        assert_eq!(accepted(&mut t, root), Decision::Accepted, "{root:?}");
    }
}

#[test]
fn a_tree_that_cannot_be_listed_whole_is_refused_and_moves_the_key() {
    type Break = (&'static str, fn(&Path));
    let breaks: [Break; 3] = [
        ("link to a directory", |d| {
            symlink("sub", d.join("odd")).unwrap()
        }),
        ("link out of the worktree", |d| {
            symlink("/usr", d.join("odd")).unwrap()
        }),
        ("nested checkout", |d| {
            fs::create_dir_all(d.join("odd/.git")).unwrap();
        }),
    ];
    for (name, make) in breaks {
        let (mut t, _) = tree("dir");
        // The names of `dir` stay the same, only the kind of `odd` changes.
        t.write("dir/odd", "a file");
        t.pass();
        let whole = t.index();
        assert_eq!(accepted(&mut t, "dir"), Decision::Accepted, "{name}");
        rm(t.env.root().join("dir/odd"));
        make(&t.env.root().join("dir"));
        t.pass();
        let broken = t.index();
        assert_ne!(t.key(&whole, "a"), t.key(&broken, "a"), "{name}");
        assert_eq!(accepted(&mut t, "dir"), Decision::Unstable, "{name}");
    }
}

/// A recursive read lists what is in them. A directory made there moves no
/// key, so no result may be saved, however deep they are.
#[test]
fn a_tree_with_node_modules_or_git_metadata_is_refused() {
    for (root, below) in [
        ("dir", "dir/node_modules/empty"),
        ("dir", "dir/nest/in/node_modules/empty"),
        ("", "node_modules/p"),
        ("", ".git/empty"),
    ] {
        let (mut t, _) = tree(root);
        fs::create_dir_all(t.env.root().join(below)).unwrap();
        t.pass();
        assert_eq!(accepted(&mut t, root), Decision::Unstable, "{below}");
    }
    // A result saved before it appeared is not current with it.
    let (mut t, _) = tree("dir");
    let before = t.index();
    assert_eq!(accepted(&mut t, "dir"), Decision::Accepted);
    let made = t.env.root().join("dir/empty/node_modules");
    mkdir(&made);
    t.pass();
    let after = t.index();
    assert_ne!(t.key(&before, "a"), t.key(&after, "a"));
    assert_eq!(accepted(&mut t, "dir"), Decision::Unstable);
    rmdir(&made);
    t.pass();
    assert_eq!(accepted(&mut t, "dir"), Decision::Accepted);
}

/// A directory that a run read keeps its name in the key when it is gone. A
/// file there and a nested checkout there are both no listing.
#[test]
fn a_directory_read_before_does_not_key_a_nested_checkout_as_a_file() {
    let learned = object! {"observed"=>array![object!{"testFile"=>file("a").json(),"paths"=>array![],"directories"=>array!["dir","dir/sub/deep"],"recursive"=>array!["dir"]}]};
    let (mut t, _) = tree("dir");
    let deep = t.env.root().join("dir/sub/deep");
    t.keying.learn(&mut t.ledger, &learned).unwrap();
    let (mut whole, mut partial) = (vec![], vec![]);
    for _ in 0..2 {
        fs::write(&deep, "a file").unwrap();
        t.pass();
        let index = t.index();
        whole.push(t.key(&index, "a").to_owned());
        assert_eq!(accepted(&mut t, "dir"), Decision::Accepted);
        rm(&deep);
        fs::create_dir_all(deep.join(".git")).unwrap();
        t.pass();
        let index = t.index();
        partial.push(t.key(&index, "a").to_owned());
        assert_eq!(accepted(&mut t, "dir"), Decision::Unstable);
        fs::remove_dir_all(&deep).unwrap();
    }
    assert_eq!(whole[0], whole[1]);
    assert_ne!(whole[1], partial[1]);
    assert_ne!(whole[0], partial[0]);
}

/// The target is outside every view, so only the tree itself can tell.
#[test]
fn a_dangling_link_whose_target_becomes_a_directory_moves_the_key() {
    let (mut t, _) = tree("dir");
    symlink("../later", t.env.root().join("dir/link")).unwrap();
    t.pass();
    let before = t.index();
    assert_eq!(accepted(&mut t, "dir"), Decision::Accepted);
    mkdir(t.env.root().join("later"));
    let pass = t.stage();
    let impact = before.impact(&t.ledger, &pass).unwrap();
    assert_eq!(impact.listing_readers, [file("a")]);
    t.accept(pass);
    let after = t.index();
    assert_ne!(t.key(&before, "a"), t.key(&after, "a"));
    assert_eq!(accepted(&mut t, "dir"), Decision::Unstable);
}

#[test]
fn an_unreadable_directory_refuses_the_result_but_not_the_pass() {
    use std::os::unix::fs::PermissionsExt;
    let (mut t, _) = tree("dir");
    let shut = t.env.root().join("dir/cache/shut");
    mkdir(&shut);
    let mode = |bits| fs::set_permissions(&shut, fs::Permissions::from_mode(bits)).unwrap();
    mode(0);
    if fs::read_dir(&shut).is_ok() {
        return mode(0o700); // root reads everything
    }
    t.pass();
    let decision = accepted(&mut t, "dir");
    mode(0o700);
    assert_eq!(decision, Decision::Unstable);
    t.pass();
    assert_eq!(accepted(&mut t, "dir"), Decision::Accepted);
}

/// A child made after its parent was read, before the pass is accepted, is
/// not in that pass. The parent's next read must differ, so the run that
/// starts on it is barred.
#[test]
fn a_directory_made_inside_the_selecting_pass_is_seen_by_the_next() {
    let (mut t, _) = tree("dir");
    let pass = t.stage();
    mkdir(t.env.root().join("dir/empty/new"));
    t.accept(pass);
    let selected = t.index();
    let next = t.stage();
    let impact = selected.impact(&t.ledger, &next).unwrap();
    assert_eq!(impact.listing_readers, [file("a")]);
    t.accept(next);
    let after = t.index();
    assert_ne!(t.key(&selected, "a"), t.key(&after, "a"));
}

#[test]
fn a_tree_beyond_the_limit_is_refused() {
    let (mut t, _) = tree("dir");
    let wide = t.env.root().join("dir/cache/wide");
    mkdir(&wide);
    for i in 0..20_000 {
        mkdir(wide.join(i.to_string()));
    }
    t.pass();
    assert_eq!(accepted(&mut t, "dir"), Decision::Unstable);
}

/// The other files of a repository the size of a large one, and directories
/// only a recursive read of the root makes a pass look at.
#[test]
#[ignore = "timing probe on a quiet host"]
fn full_pass_cost_with_a_recursive_read_of_the_root() {
    let ms = |start: std::time::Instant| start.elapsed().as_secs_f64() * 1e3;
    for (named, ignored, readers) in [
        (2500, 0, 0),
        (2500, 0, 1),
        (2500, 2500, 0),
        (2500, 2500, 1),
        (2500, 2500, 25),
        (2500, 17000, 0),
        (2500, 17000, 1),
        (2500, 17000, 5),
    ] {
        let mut t = Fixture::new();
        for i in 0..2471 {
            t.add(&format!("test{i}"), &[]);
        }
        t.write(".gitignore", "out/\n");
        for i in 0..named {
            t.write(&format!("d{}/e{}/f{i}/file", i % 10, i % 100), "x");
        }
        for i in 0..ignored {
            let dir = format!("out/d{}/e{}/f{i}", i % 10, i % 100);
            fs::create_dir_all(t.env.root().join(dir)).unwrap();
        }
        let rows = (0..readers)
            .map(|i| object! {"testFile"=>file(&format!("test{i}")).json(),"paths"=>array![],"directories"=>array![""],"recursive"=>array![""]})
            .collect();
        let learned = object! {"observed"=>Value::Array(rows)};
        t.keying.learn(&mut t.ledger, &learned).unwrap();
        t.index();
        let mut cost = vec![];
        for _ in 0..5 {
            let start = std::time::Instant::now();
            let pass = t.stage();
            let stage = ms(start);
            t.accept(pass);
            let start = std::time::Instant::now();
            t.refresh().unwrap().unwrap();
            cost.push((stage, ms(start)));
        }
        eprintln!(
            "{named} named, {ignored} ignored, {readers} readers: (pass, keys) ms {cost:.0?}"
        );
    }
}
