use super::*;
use squeal_engine::keying::GlobListings;
use squeal_wire::runner::ModuleGlobs;

#[test]
fn replay_expanded_globs_for_another_importer_without_observing_runs() {
    let mut t = Fixture::new();
    t.policy.insert("observe", object! {"runtimeInputs"=>false});
    t.write("data/nested/file", "old");
    t.add("a", &["module"]);
    t.closures[0].globs = Some(vec![ModuleGlobs {
        path: "module".into(),
        directories: vec!["".into(), "data".into(), "data".into()],
        recursive: vec!["data".into()],
    }]);
    t.pass();
    t.index();
    let mut seed = t.keying.glob_delta(&t.ledger).unwrap();
    assert_eq!(
        seed,
        [GlobListings {
            project: "app".into(),
            module: "module".into(),
            listings: vec!["./".into(), "data/".into(), "data/nested/".into()]
        }]
    );
    t.index();
    assert_eq!(t.keying.glob_delta(&t.ledger).unwrap(), seed);
    drop(t);

    let mut b = Fixture::new();
    b.policy.insert("observe", object! {"runtimeInputs"=>false});
    b.add("b", &["module"]);
    b.add("control", &["unrelated"]);
    b.write("data/nested/file", "old");
    b.pass();
    let cold = b.index();
    seed.push(GlobListings {
        project: "app".into(),
        module: "module".into(),
        listings: vec!["extra/".into(), "data/".into()],
    });
    seed.push(GlobListings {
        project: "peer".into(),
        module: "module".into(),
        listings: vec!["foreign/".into()],
    });
    for _ in 0..2 {
        b.keying.seed_globs(&mut b.ledger, &seed).unwrap();
    }
    let restored = b.index();
    assert!(b.keying.glob_delta(&b.ledger).unwrap().is_empty());
    assert_ne!(b.key(&cold, "b"), b.key(&restored, "b"));
    assert_eq!(b.key(&cold, "control"), b.key(&restored, "control"));
    assert_eq!(
        restored
            .get(&b.ledger, &file("b"))
            .unwrap()
            .closure_paths(&b.ledger)
            .unwrap(),
        ["./", "b", "data/", "data/nested/", "extra/", "module"]
    );
    b.write("data/nested/new", "added");
    let pass = b.stage();
    assert_eq!(
        restored.impact(&b.ledger, &pass).unwrap().listing_readers,
        [file("b")]
    );
    b.accept(pass);
    let changed = b.index();
    assert_ne!(b.key(&restored, "b"), b.key(&changed, "b"));
    assert_eq!(b.key(&restored, "control"), b.key(&changed, "control"));
}

#[test]
fn new_expansions_extend_the_seed_but_only_growth_needs_writing() {
    let mut t = Fixture::new();
    let mut row = GlobListings {
        project: "app".into(),
        module: "module".into(),
        listings: vec!["old/".into(), "data/".into()],
    };
    t.keying
        .seed_globs(&mut t.ledger, std::slice::from_ref(&row))
        .unwrap();
    t.add("a", &["module"]);
    t.write("data/nested/file", "new");
    t.closures[0].globs = Some(vec![ModuleGlobs {
        path: "module".into(),
        directories: vec!["data".into()],
        recursive: vec!["data".into()],
    }]);
    t.pass();
    let index = t.index();
    assert_eq!(
        index
            .get(&t.ledger, &file("a"))
            .unwrap()
            .closure_paths(&t.ledger)
            .unwrap(),
        ["a", "data/", "data/nested/", "module", "old/"]
    );
    row.listings = vec!["data/nested/".into()];
    assert_eq!(t.keying.glob_delta(&t.ledger).unwrap(), [row]);
}

#[test]
fn rejects_non_listing_and_escaping_glob_seeds() {
    let mut t = Fixture::new();
    for marker in ["file", "/", "../dir/", "dir//"] {
        let row = GlobListings {
            project: "app".into(),
            module: "module".into(),
            listings: vec![marker.into()],
        };
        assert!(
            t.keying.seed_globs(&mut t.ledger, &[row]).is_err(),
            "{marker}"
        );
    }
}
