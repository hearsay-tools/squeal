//! 032-1248. A preload that `NODE_OPTIONS` has by an absolute path outside the
//! worktree: the runner names it by its relative path, `../` in front.
use super::*;
use squeal_keys::files::{ObjectFormat, blob_hash};
use std::{fs, os::unix::fs::symlink, path::PathBuf};

/// One test, and a preload beside the worktree with its name from there.
fn tree() -> (Fixture, PathBuf, String) {
    let mut t = Fixture::new();
    t.write("setup.js", "1");
    t.add("a", &[]);
    let boot = t.env.root().with_extension("boot.cjs");
    let name = format!("../{}", boot.file_name().unwrap().to_str().unwrap());
    t.environments[0].runner.files = vec![name.clone(), "setup.js".into()];
    (t, boot, name)
}

/// As `runnerFiles` of 0.1.812 has it, so both find each other's results.
fn keyed(t: &mut Fixture, name: &str, hash: Option<String>) -> String {
    t.pass();
    let index = t.index();
    let files = &index.projects["app"].environment.descriptor.files;
    let setup = blob_hash(b"1", ObjectFormat::Sha1);
    let expected = [(name.into(), hash), ("setup.js".into(), Some(setup))];
    assert_eq!(files, &expected);
    t.key(&index, "a").to_owned()
}

#[test]
fn a_preload_outside_the_worktree_is_keyed_by_its_name_and_bytes() {
    let (mut t, boot, name) = tree();
    let hash = |text: &str| Some(blob_hash(text.as_bytes(), ObjectFormat::Sha1));
    fs::write(&boot, "one").unwrap();
    let one = keyed(&mut t, &name, hash("one"));
    fs::write(&boot, "two").unwrap();
    let two = keyed(&mut t, &name, hash("two"));
    fs::write(&boot, "one").unwrap();
    assert_eq!(keyed(&mut t, &name, hash("one")), one);
    fs::remove_file(&boot).unwrap();
    let gone = keyed(&mut t, &name, None);
    assert!(one != two && one != gone && two != gone);
    // A folder or a device is no file, and a link is its target.
    fs::create_dir(&boot).unwrap();
    assert_eq!(keyed(&mut t, &name, None), gone);
    fs::remove_dir(&boot).unwrap();
    symlink("elsewhere", &boot).unwrap();
    keyed(&mut t, &name, hash("elsewhere"));
    fs::remove_file(&boot).unwrap();
}

/// Each kind of name that the ledger refuses, from each place where a runner
/// names what a whole project reads. All count by their bytes.
#[test]
fn a_name_that_no_worktree_has_ends_no_listing_and_counts_by_its_bytes() {
    let (mut t, boot, name) = tree();
    let absolute = boot.to_str().unwrap().to_owned();
    let runner = &mut t.environments[0].runner;
    runner
        .files
        .extend([absolute.clone(), "a//b".into(), "nul\0".into()]);
    t.environments[0].optional_files = vec!["../.env".into()];
    let row = object! {"project"=>"app","paths"=>array![format!("./{name}")]};
    let report = object! {"environmentObserved"=>array![row]};
    t.keying.learn(&mut t.ledger, &report).unwrap();
    let mut seen = |text: &str| {
        fs::write(&boot, text).unwrap();
        t.pass();
        let index = t.index();
        let files = &index.projects["app"].environment.descriptor.files;
        let hash = Some(blob_hash(text.as_bytes(), ObjectFormat::Sha1));
        for name in [&name, &absolute, &format!("./{name}")] {
            assert!(files.contains(&(name.clone(), hash.clone())), "{files:?}");
        }
        for name in ["a//b", "nul\0", "../.env"] {
            assert!(files.contains(&(name.into(), None)), "{files:?}");
        }
        t.key(&index, "a").to_owned()
    };
    let one = seen("one");
    assert_ne!(seen("two"), one);
    assert_eq!(seen("one"), one);
    fs::remove_file(&boot).unwrap();
}

/// What only one test imports costs only the results of that one.
#[test]
fn an_import_that_no_worktree_has_costs_only_its_own_test() {
    let mut t = Fixture::new();
    t.add("a", &["../elsewhere.js"]);
    t.add("b", &[]);
    let row = object! {"testFile"=>file("b").json(),"paths"=>array![],
    "directories"=>array!["../dir"],"recursive"=>array!["../dir"],
    "forgotten"=>object! {"paths"=>array!["../gone"]}};
    let report = object! {"observed"=>array![row]};
    t.keying.learn(&mut t.ledger, &report).unwrap();
    t.pass();
    let index = t.index();
    let key = |test| index.get(&t.ledger, &file(test)).unwrap();
    let why = key("a").outside.as_deref().unwrap();
    assert!(why.contains("\"../elsewhere.js\""), "{why}");
    assert_eq!(key("a").view, None);
    assert!(key("b").outside.is_none() && key("b").view.is_some());
}
