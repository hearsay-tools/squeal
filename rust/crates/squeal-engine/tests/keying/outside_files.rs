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
