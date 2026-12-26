//! 032-763. Many tests read the same folder with all that is below it. One key
//! step finds out once what that is, and the next one finds out again.
use super::*;
use squeal_wire::runner::ModuleGlobs;

const READERS: usize = 12;

/// Three folders: the root, `dir`, and `dir/sub` within it. Each has readers,
/// `none` reads nothing, and a module that all tests load has a glob on `dir`.
fn repo() -> Fixture {
    let mut t = Fixture::new();
    t.write("dir/sub/deep/file", "x");
    t.write("dir/other/file", "x");
    t.write("beside/file", "x");
    t.add("none", &[]);
    let folders = ["", "dir", "dir/sub"];
    let mut rows = vec![];
    for n in 0..READERS {
        let name = format!("t{n:02}");
        t.add(&name, &["module"]);
        t.closures.last_mut().unwrap().globs = Some(vec![ModuleGlobs {
            path: "module".into(),
            directories: vec!["dir".into()],
            recursive: vec!["dir".into()],
        }]);
        let dir = folders[n % folders.len()];
        rows.push(object! {"testFile"=>file(&name).json(),"paths"=>array![],"directories"=>array![dir],"recursive"=>array![dir]});
    }
    let read = object! {"observed"=>Value::Array(rows)};
    t.keying.learn(&mut t.ledger, &read).unwrap();
    t
}

/// The folders that the key of this test names.
fn folders(t: &Fixture, index: &squeal_engine::keying::Index, name: &str) -> Vec<String> {
    let key = index.get(&t.ledger, &file(name)).unwrap();
    let mut names = key.closure_paths(&t.ledger).unwrap();
    names.retain(|n| n.ends_with('/'));
    names
}

#[test]
fn a_key_step_searches_a_folder_once_for_all_its_readers() {
    let mut t = repo();
    t.index();
    let before = t.listing.searches();
    let index = t.refresh().unwrap().unwrap();
    let step = t.listing.searches() - before;
    assert_eq!(step, 3, "one for each folder, not for each reader");

    let dir = ["dir/", "dir/other/", "dir/sub/", "dir/sub/deep/"];
    let all: Vec<_> = ["./", "beside/"].into_iter().chain(dir).collect();
    for n in 0..READERS {
        // The glob adds `dir` to the readers of `dir/sub`.
        let expected = if n % 3 == 0 { &all[..] } else { &dir };
        assert_eq!(folders(&t, &index, &format!("t{n:02}")), expected, "{n}");
    }
    assert!(folders(&t, &index, "none").is_empty());

    // What the last step found is not kept.
    t.write("dir/new/file", "x");
    t.pass();
    let index = t.index();
    for n in 0..READERS {
        let found = folders(&t, &index, &format!("t{n:02}"));
        assert!(found.iter().any(|f| f == "dir/new/"), "{n}: {found:?}");
    }
}
