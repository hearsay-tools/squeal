//! The packed import graph of a test goes on while the graph is the same
//! (032-548, 032-554, 032-559).
use super::*;
use squeal_engine::keying::Packed;
use squeal_wire::runner::ModuleGlobs;

fn imports(t: &Fixture, path: &str, on: &[&str]) -> Vec<std::sync::Arc<FileImports>> {
    let bytes = std::fs::read(t.env.root().join(path)).unwrap();
    vec![std::sync::Arc::new(FileImports {
        path: path.into(),
        sha1: squeal_keys::digest::sha1_hex(&[&bytes]),
        static_paths: on.iter().map(|&p| p.into()).collect(),
        dynamic: vec![],
    })]
}

/// The hash of the pack: what `make` says, unless the graph has one already.
fn pack(t: &Fixture, index: &squeal_engine::keying::Index, make: &str) -> String {
    let made = || {
        Ok(Packed {
            hash: make.into(),
            bytes: Box::default(),
        })
    };
    let key = index.get(&t.ledger, &file("a")).unwrap();
    key.pack.get(made).unwrap().hash.clone()
}

/// New bytes with the same imports keep the pack; other imports do not.
fn graph_goes_on(mut t: Fixture) {
    t.closures[0].imports = Some(imports(&t, "a", &["helper"]));
    t.pass();
    let first = t.index();
    assert_eq!(pack(&t, &first, "one"), "one");
    let again = t.index();
    assert_eq!(pack(&t, &again, "two"), "one", "nothing moved");
    t.write("a", "new bytes");
    t.closures[0].imports = Some(imports(&t, "a", &["helper"]));
    t.pass();
    let edited = t.index();
    assert_ne!(t.key(&first, "a"), t.key(&edited, "a"));
    assert_eq!(pack(&t, &edited, "three"), "one", "the same imports");
    t.closures[0].imports = Some(imports(&t, "a", &["helper", "other"]));
    let moved = t.index();
    assert_eq!(pack(&t, &moved, "four"), "four", "other imports");
}

fn fixture() -> Fixture {
    let mut t = Fixture::new();
    t.write("helper", "helper");
    t.write("other", "other");
    t.add("a", &["helper", "other"]);
    t
}

#[test]
fn a_plain_walk_keeps_its_packed_graph() {
    graph_goes_on(fixture());
}

#[test]
fn a_walk_with_a_glob_keeps_its_packed_graph() {
    let mut t = fixture();
    t.write("data/file", "old");
    t.closures[0].globs = Some(vec![ModuleGlobs {
        path: "helper".into(),
        directories: vec!["data".into()],
        recursive: vec!["data".into()],
    }]);
    graph_goes_on(t);
}

#[test]
fn a_walk_that_reads_the_git_folder_keeps_its_packed_graph() {
    let mut t = fixture();
    t.closures[0].paths.push(".git".into());
    graph_goes_on(t);
}

/// Also when the runner's answer for each is a copy of its own.
#[test]
fn test_files_share_the_row_of_a_module() {
    let mut t = fixture();
    t.add("b", &["helper"]);
    for at in 0..2 {
        t.closures[at].imports = Some(imports(&t, "helper", &["other"]));
    }
    t.pass();
    let first = t.index();
    let row = |index: &squeal_engine::keying::Index, name| {
        let key = index.get(&t.ledger, &file(name)).unwrap();
        key.imports.as_ref().unwrap()[0].clone()
    };
    assert!(std::sync::Arc::ptr_eq(&row(&first, "a"), &row(&first, "b")));
    let (path, target) = (t.id("helper"), t.id("other"));
    assert_eq!(row(&first, "a").path, path);
    assert_eq!(row(&first, "a").static_paths, [target]);
}
