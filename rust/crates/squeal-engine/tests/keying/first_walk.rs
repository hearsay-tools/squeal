//! 032-1220. Only the first run that lists a folder with everything below it says
//! that it does. The key held each of these folders already, one by one.
use super::*;
use squeal_engine::{
    outcomes::{Completion, Decision, Outcomes},
    revision::Disk,
};
use squeal_keys::{files::ObjectFormat, volatile::TempRoots};
use std::{fs, os::unix::fs::symlink, path::Path};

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

/// The first run that lists all of `dir`. It read `paths` too. `during` is what
/// happens meanwhile.
fn first(t: &mut Fixture, paths: &[&str], during: fn(&Path)) -> Decision {
    let flat = report(&[], &HELD, &[]);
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

/// The key held every folder below `dir` already, so nothing can have been there
/// that the run did not tell: no second run (032-1309), also when it read a file
/// that no key held (032-1220).
#[test]
fn a_first_walk_counts_when_the_key_held_every_folder() {
    for paths in [&[][..], &["other"]] {
        let mut t = tree();
        let decision = first(&mut t, paths, quiet);
        assert_eq!(decision, Decision::Accepted, "{paths:?}");
        assert_eq!(run(&mut t, paths, quiet), Decision::Accepted, "{paths:?}");
    }
}

/// Node lists what is behind a link too. The listing of `dir` has only its name.
#[test]
fn a_link_that_led_to_a_folder_needs_a_second_run() {
    for paths in [&[][..], &["other"]] {
        let mut t = tree();
        symlink("../far", t.env.root().join("dir/link")).unwrap();
        let gone = |root: &Path| fs::remove_dir_all(root.join("far")).unwrap();
        let decision = first(&mut t, paths, gone);
        assert_ne!(decision, Decision::Accepted, "{paths:?}");
        // Now it leads nowhere, before the run and after it.
        assert_eq!(run(&mut t, paths, quiet), Decision::Accepted, "{paths:?}");
    }
}
