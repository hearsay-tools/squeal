//! 032-1220. Only the first run that lists a folder with everything below it says
//! that it does. If the key held each of these folders already, that run counts.
//! What came and went while it lasted: `assembly/listings.rs`.
use super::*;
use squeal_engine::{
    outcomes::{Completion, Decision, Outcomes},
    revision::Disk,
};
use squeal_keys::{files::ObjectFormat, volatile::TempRoots};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
};

const HELD: [&str; 8] = [
    "dir",
    "dir/cache",
    "dir/cache/deep",
    "dir/empty",
    "dir/nest",
    "dir/nest/in",
    "dir/sub",
    "dir/sub/deep",
];

fn report(paths: &[&str], flat: &[&str], recursive: &[&str]) -> Value {
    let list = |names: &[&str]| Value::Array(names.iter().map(|&n| n.into()).collect());
    object! {
        "end"=>"completed","durationMs"=>1,"failure"=>Value::Null,
        "completedFiles"=>array![file("a").json()],"fileErrors"=>array![],
        "results"=>array![object!{"check"=>object!{"kind"=>"test","project"=>"app","testPath"=>"a","fullName"=>"reads"},"outcome"=>"pass","durationMs"=>1,"errors"=>array![],"location"=>Value::Null}],
        "observed"=>array![object!{"testFile"=>file("a").json(),"paths"=>list(paths),"directories"=>list(flat),"recursive"=>list(recursive)}]
    }
}

/// `sub` has a file, `cache` only ignored ones, the others are empty.
fn tree() -> Fixture {
    let mut t = Fixture::new();
    t.add("a", &[]);
    t.write(".gitignore", "cache/\n");
    t.write("other", "x");
    t.write("far/file", "x");
    t.write("dir/sub/deep/file", "x");
    t.write("dir/cache/deep/kept", "ignored");
    for name in ["dir/empty", "dir/nest/in"] {
        fs::create_dir_all(t.env.root().join(name)).unwrap();
    }
    t
}

/// The first run that lists all of `dir`, with a key that holds the listings of
/// `held` one by one. It read `paths` too. `during` is what happens meanwhile.
fn first(t: &mut Fixture, held: &[&str], paths: &[&str], during: fn(&Path)) -> Decision {
    let flat = report(&[], held, &[]);
    t.keying.learn(&mut t.ledger, &flat).unwrap();
    t.pass();
    run(t, paths, during)
}

fn run(t: &mut Fixture, paths: &[&str], during: fn(&Path)) -> Decision {
    let f = file("a");
    let selection = t.index().selection(&t.ledger, &f).unwrap();
    let selection = selection.with_top(t.listing.top());
    let mut outcomes = Outcomes::new("tree", TempRoots::new(&["/tmp"]));
    outcomes
        .start(1, "run", &t.ledger, vec![selection])
        .unwrap();
    during(t.env.root());
    let report = report(paths, &["dir"], &["dir"]);
    t.keying.learn(&mut t.ledger, &report).unwrap();
    t.pass();
    let after = t.index();
    let mut disk = Disk::new(t.env.root(), ObjectFormat::Sha1, || 1234).unwrap();
    let end = Completion::Report(&report);
    let now = |r: &_| Some(after.current(&t.ledger, r)?.with_top(t.listing.top()));
    let batch = outcomes
        .finish(1, end, &t.ledger, &mut disk, 1234, now)
        .unwrap();
    batch.files[0].decision
}

fn quiet(_: &Path) {}

#[test]
fn a_first_walk_of_folders_that_the_key_held_counts() {
    let mut t = tree();
    assert_eq!(first(&mut t, &HELD, &[], quiet), Decision::Accepted);
}

#[test]
fn a_first_walk_counts_only_if_the_key_held_each_folder() {
    for (n, lacks) in HELD.into_iter().enumerate() {
        // Git vouches for the folders with files that it lists.
        if lacks.starts_with("dir/sub") {
            continue;
        }
        let mut t = tree();
        let held: Vec<_> = HELD.into_iter().filter(|&dir| dir != lacks).collect();
        assert_ne!(
            first(&mut t, &held, &[], quiet),
            Decision::Accepted,
            "{n}: {lacks}"
        );
        // The key has it now.
        assert_eq!(run(&mut t, &[], quiet), Decision::Accepted, "{lacks}");
    }
}

#[test]
fn a_first_walk_does_not_count_if_a_held_folder_got_a_file() {
    let changes: [fn(&Path); 4] = [
        |root| fs::write(root.join("dir/empty/new"), "").unwrap(),
        |root| fs::write(root.join("dir/cache/deep/new"), "").unwrap(),
        |root| fs::create_dir(root.join("dir/nest/in/new")).unwrap(),
        |root| fs::remove_dir(root.join("dir/empty")).unwrap(),
    ];
    for (n, change) in changes.into_iter().enumerate() {
        let mut t = tree();
        let decision = first(&mut t, &HELD, &[], change);
        assert_ne!(decision, Decision::Accepted, "{n}");
    }
}

/// Node lists what is behind a link too. The listing of `dir` has only its name.
#[test]
fn a_link_that_led_to_a_folder_needs_a_second_run() {
    for paths in [&[][..], &["other"]] {
        let mut t = tree();
        symlink("../far", t.env.root().join("dir/link")).unwrap();
        let gone = |root: &Path| fs::remove_dir_all(root.join("far")).unwrap();
        assert_ne!(
            first(&mut t, &HELD, paths, gone),
            Decision::Accepted,
            "{paths:?}"
        );
        // Now it leads nowhere, before the run and after it.
        assert_eq!(run(&mut t, paths, quiet), Decision::Accepted, "{paths:?}");
    }
}

/// An ignored one: git refuses a tree with another that it cannot read.
fn mode(root: &Path, mode: u32) {
    let mode = fs::Permissions::from_mode(mode);
    fs::set_permissions(root.join("dir/cache/deep"), mode).unwrap();
}

#[test]
fn a_folder_that_could_not_be_listed_at_either_end_refuses_the_walk() {
    type End = (u32, fn(&Path));
    let ends: [End; 2] = [
        (0o000, |root| mode(root, 0o755)),
        (0o755, |root| mode(root, 0o000)),
    ];
    for (before, during) in ends {
        let mut t = tree();
        let root = t.env.root().to_owned();
        mode(&root, 0o000);
        let always = fs::read_dir(root.join("dir/cache/deep")).is_ok();
        mode(&root, before);
        let decision = first(&mut t, &HELD, &[], during);
        mode(&root, 0o755);
        // Root reads it all the same.
        assert!(always || decision != Decision::Accepted, "{before:o}");
    }
}
