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

#[test]
fn runtime_expansion_delta_excludes_reports_peer_markers_and_module_globs() {
    let mut t = Fixture::new();
    t.add("a", &["module"]);
    t.add("b", &["module"]);
    t.write("data/new/file", "local");
    t.write("data/known/file", "seeded");
    t.write("flat/child/file", "not recursive");
    t.write("glob/child/file", "module");
    t.closures[0].globs = Some(vec![ModuleGlobs {
        path: "module".into(),
        directories: vec!["glob".into()],
        recursive: vec!["glob".into()],
    }]);
    let report = object! {"observed"=>array![object! {
        "testFile"=>file("a").json(), "paths"=>array![],
        "directories"=>array!["data", "data/known", "flat"], "recursive"=>array!["data"]
    }]};
    t.keying.learn(&mut t.ledger, &report).unwrap();
    t.pass();
    let index = t.index();
    let paths = |name| {
        index
            .get(&t.ledger, &file(name))
            .unwrap()
            .closure_paths(&t.ledger)
            .unwrap()
    };
    assert_eq!(
        paths("a"),
        [
            "a",
            "data/",
            "data/known/",
            "data/new/",
            "flat/",
            "glob/",
            "glob/child/",
            "module"
        ]
    );
    assert_eq!(paths("b"), ["b", "glob/", "glob/child/", "module"]);
    t.index();
    assert_eq!(
        t.keying.listing_delta(&t.ledger).unwrap(),
        [(file("a"), vec!["data/new/".to_owned()])]
    );
    assert_eq!(
        t.keying.glob_delta(&t.ledger).unwrap()[0].listings,
        ["glob/", "glob/child/"]
    );
}

/// 032-525: a walk is as old as the scan that made it. A directory that a
/// runner names must have been observed before that scan, so its first look
/// starts over. For one that a glob lists, the engine asks for the walks with
/// that glob instead (032-560).
#[test]
fn only_a_directory_that_no_runner_names_leaves_the_walks_alone() {
    let globs = || {
        Some(vec![ModuleGlobs {
            path: "module".into(),
            directories: vec!["data".into()],
            recursive: vec![],
        }])
    };
    for (walked, startup, alone) in [(false, "", true), (true, "", true), (false, "data/", false)] {
        let mut t = Fixture::new();
        t.write("data/file", "x");
        t.add("a", &["module"]);
        t.index();
        assert!(!t.keying.awaits_own_look(&t.ledger));
        let read = object! {
            "testFile"=>file("a").json(), "paths"=>array![], "directories"=>array!["data"]
        };
        let report = object! {"observed"=>array![read]};
        t.keying.learn(&mut t.ledger, &report).unwrap();
        if walked {
            t.closures[0].globs = globs();
        }
        if !startup.is_empty() {
            t.environments[0].runner.files.push(startup.into());
        }
        assert!(t.refresh().unwrap().is_none());
        assert_eq!(t.keying.awaits_own_look(&t.ledger), alone);
        let pass = t.stage();
        assert_eq!(pass.moved(), ["data/"]);
        assert!(pass.first_seen());
        t.accept(pass);
        assert!(t.refresh().unwrap().is_some());
        assert!(!t.keying.awaits_own_look(&t.ledger));
        t.write("data/more", "y");
        assert!(!t.stage().first_seen());
    }
}
