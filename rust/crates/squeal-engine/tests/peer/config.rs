use super::fixture::*;
use squeal_engine::{
    assembly::{Seed, Write},
    keying::GlobListings,
};
use squeal_json::{Value, array, object};
use std::fs;

fn startup(project: &str, path: &str) -> Value {
    object! {"environmentObserved" => array![object! {
        "project" => project, "paths" => array![path]
    }]}
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn reload_uses_growth_before_and_during_discovery() {
    let t = Scratch::new(true);
    let mut w = t.start("w", "first", Seed::default());
    settle(&mut w);
    w.hold_until(Some(u64::MAX));
    let before = union(
        startup("future", "w.mjs"),
        object! {"observed" => array![object! {
            "testFile" => object! {"project" => "future", "path" => "a.test.mjs"},
            "paths" => array!["p.mjs"], "directories" => array![]
        }]},
    );
    let glob = |marker: &str| GlobListings {
        project: "future".into(),
        module: "a.test.mjs".into(),
        listings: vec![marker.into()],
    };
    // Even a project outside this selection must validate atomically. A leak
    // of the startup path would change the reloaded environment below.
    assert!(
        w.merge_shared(Some(&startup("future", "leak.mjs")), &[glob("bad")])
            .is_err()
    );
    assert!(!w.merge_shared(Some(&before), &[]).unwrap());
    assert!(w.status().files[0].current);
    assert!(w.quiet().unwrap());
    let globs = [glob("assets/")];
    assert!(!w.merge_shared(None, &globs).unwrap());
    assert!(w.control().ready && w.control().quiet);

    let config = t.0.join("w/squeal.config.json");
    let policy = fs::read_to_string(&config)
        .unwrap()
        .replace("\"app\"", "\"future\"");
    fs::write(config, policy).unwrap();
    w.reconcile();
    until(|| {
        assert!(!ready(&mut w));
        w.control().hosts == 1
    });
    let during = startup("future", "during.mjs");
    assert!(!w.merge_shared(Some(&during), &[]).unwrap());
    assert!(!w.control().ready);
    until(|| {
        step(&mut w);
        if let Some((token, write)) = w.pending() {
            if let Write::Inventory(index) = write {
                let file = w.inventory_files().next().unwrap();
                assert_eq!(file.project, "future");
                let paths = index
                    .get(w.ledger(), &file)
                    .unwrap()
                    .closure_paths(w.ledger())
                    .unwrap();
                assert!(paths.contains(&"p.mjs".into()) && paths.contains(&"assets/".into()));
                let env = index.projects["future"].walk_files(w.ledger()).unwrap();
                assert!(env.contains(&"w.mjs".into()) && env.contains(&"during.mjs".into()));
                assert!(!env.contains(&"leak.mjs".into()));
            }
            w.ack(token).unwrap();
        }
        w.control().ready
    });
    let key = w.status().files.remove(0).key;
    let all = union(before, during);
    assert!(!w.merge_shared(Some(&all), &globs).unwrap());
    // The historical app slot must not mask which project is selected now.
    assert!(
        !w.merge_shared(Some(&startup("app", "old.mjs")), &[])
            .unwrap()
    );
    let mixed = union(startup("app", "more.mjs"), startup("future", "new.mjs"));
    assert!(w.merge_shared(Some(&mixed), &[]).unwrap());
    assert!(!w.control().ready);
    until(|| ready(&mut w));
    assert_ne!(w.status().files[0].key, key);
    assert!(!w.merge_shared(Some(&mixed), &[]).unwrap());
    w.shutdown().unwrap();

    let seed = Seed {
        observed: Some(all),
        globs: globs.into(),
        ..Seed::default()
    };
    let mut restarted = t.start("w", "restart", seed);
    restarted.hold_until(Some(u64::MAX));
    until(|| ready(&mut restarted));
    assert_eq!(restarted.status().files[0].key, key);
    restarted.shutdown().unwrap();
}
