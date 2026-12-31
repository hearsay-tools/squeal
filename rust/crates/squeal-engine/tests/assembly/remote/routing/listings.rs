use super::*;
use crate::listings::{Edit, UNNAMED, project, refuses, saves};

fn listing(t: &Scratch, recursive: Value) -> WorktreeEngine {
    project(t);
    let e = setup(
        t,
        lane("box", "not-run"),
        object! {"files"=>array!["a.test.mjs"],"list"=>object!{"directories"=>array!["data"],"recursive"=>recursive}},
    );
    e.wake_remote(true).unwrap();
    e
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn routed_flat_listing_is_saved() {
    let t = Scratch::new("flat");
    saves(listing(&t, array![]), Some("box"));
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn routed_recursive_listing_is_saved() {
    let t = Scratch::new("recursive");
    saves(listing(&t, array!["data"]), Some("box"));
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn routed_listing_moved_during_the_run_is_refused() {
    for edit in [Edit::Added, Edit::Reverted] {
        for dir in ["data", "data/sub/deep"] {
            let t = Scratch::new("moved");
            refuses(&t, listing(&t, array!["data"]), dir, edit);
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_change_in_an_unnamed_directory_during_a_routed_run_is_refused() {
    for (dir, edit) in UNNAMED {
        let t = Scratch::new("unnamed");
        refuses(&t, listing(&t, array!["data"]), dir, edit);
    }
}

/// Each folder is in the key already, one by one, and the run also reads a file
/// that is not (032-1220).
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_first_walk_on_a_machine_does_not_count_with_a_new_file_either() {
    let dirs = array![
        "data",
        "data/cache",
        "data/cache/deep",
        "data/empty",
        "data/nest",
        "data/nest/in",
        "data/sub",
        "data/sub/deep"
    ];
    for (recursive, first) in [
        (array![], Decision::Accepted),
        (array!["data"], Decision::Stale),
    ] {
        let t = Scratch::new("first-walk");
        project(&t);
        t.write("other", "x");
        fs::write(t.0.join("guest"), r#"{"other":true}"#).unwrap();
        let config = t.0.join(".config/squeal");
        fs::create_dir_all(&config).unwrap();
        let pools = object! {"repositories"=>object!{t.0.join("repo").to_str().unwrap()=>lane("box", "not-run")}};
        fs::write(config.join("pools.json"), to_string(&pools)).unwrap();
        let held = object! {"testFile"=>object!{"project"=>"","path"=>"a.test.mjs"},"paths"=>array![],"directories"=>dirs.clone()};
        let seed = Seed {
            observed: Some(object! {"observed"=>array![held]}),
            ..Seed::default()
        };
        let list =
            object! {"paths"=>array!["other"],"directories"=>array!["data"],"recursive"=>recursive};
        let peer = object! {"files"=>array!["a.test.mjs"],"list"=>list};
        let mut e = seeded_peer(&t, peer, None, t.reg(), seed, |_| {});
        e.wake_remote(true).unwrap();
        assert_eq!(result(&mut e, 0).files[0].decision, first);
        if first != Decision::Accepted {
            assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
        }
        e.shutdown().unwrap();
    }
}

/// The store names the folders of a recursive read one by one, as an import and
/// the stable release do, and does not say that it was one (032-1309).
fn restored(t: &Scratch, dirs: &[&str]) -> WorktreeEngine {
    let config = t.0.join(".config/squeal");
    fs::create_dir_all(&config).unwrap();
    let pools = object! {"repositories"=>object!{t.0.join("repo").to_str().unwrap()=>lane("box", "not-run")}};
    fs::write(config.join("pools.json"), to_string(&pools)).unwrap();
    let dirs: Vec<_> = dirs.iter().map(|&d| Value::from(d)).collect();
    let held = object! {"testFile"=>object!{"project"=>"","path"=>"a.test.mjs"},"paths"=>array![],"directories"=>dirs};
    let seed = Seed {
        observed: Some(object! {"observed"=>array![held]}),
        ..Seed::default()
    };
    let list = object! {"directories"=>array!["data"],"recursive"=>array!["data"]};
    let peer = object! {"files"=>array!["a.test.mjs"],"list"=>list};
    let e = seeded_peer(t, peer, None, t.reg(), seed, |_| {});
    e.wake_remote(true).unwrap();
    e
}
/// All folders below `data`, and those that hold a file of the project.
const ALL: [&str; 8] = [
    "data",
    "data/cache",
    "data/cache/deep",
    "data/empty",
    "data/nest",
    "data/nest/in",
    "data/sub",
    "data/sub/deep",
];
const TRACKED: [&str; 3] = ["data", "data/sub", "data/sub/deep"];

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_walk_whose_folders_the_store_names_needs_no_second_run() {
    for (dirs, link, first) in [
        (&ALL[..], false, true),
        (&TRACKED[..], false, false),
        // It can have led to a folder when the run began.
        (&ALL[..], true, false),
    ] {
        println!("{} {link}", dirs.len());
        let t = Scratch::new("restored-walk");
        project(&t);
        if link {
            std::os::unix::fs::symlink("one.txt", t.0.join("repo/data/link")).unwrap();
        }
        let mut e = restored(&t, dirs);
        let mut seen = vec![result(&mut e, 0).files[0].decision];
        if !first {
            seen.push(result(&mut e, 0).files[0].decision);
        }
        assert_eq!(seen[0] == Decision::Accepted, first, "{seen:?}");
        assert_eq!(seen.last(), Some(&Decision::Accepted), "{seen:?}");
        e.shutdown().unwrap();
    }
}

/// Also what no file of the project names, and what is as before when it ends.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_change_during_a_walk_whose_folders_the_store_names_is_refused() {
    for edit in [Edit::Added, Edit::Reverted, Edit::Directory] {
        for dir in ["data", "data/cache/deep", "data/empty"] {
            println!("{dir} {edit:?}");
            let t = Scratch::new("restored-moved");
            project(&t);
            fs::write(t.0.join("gate"), "").unwrap();
            let mut e = restored(&t, &ALL);
            until(|| {
                assert!(pump(&mut e, 0).is_none());
                t.0.join("entered").exists()
            });
            edit.make(&t.0.join("repo").join(dir));
            fs::remove_file(t.0.join("gate")).unwrap();
            let first = result(&mut e, 0);
            assert_ne!(first.files[0].decision, Decision::Accepted, "{first:?}");
            e.shutdown().unwrap();
        }
    }
}

// 032-1106. B's first run is held after A has taught the engine the folder.
fn held_reader(t: &Scratch, recursive: Value) -> WorktreeEngine {
    fs::create_dir(t.0.join("repo/data")).unwrap();
    t.write("data/file", "seed");
    t.write("b.test.mjs", "// b");
    t.write("squeal.config.json",r#"{"runner":{"tierSize":1,"backlogTierSize":1},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    fs::write(t.0.join("hold-run-b.test.mjs"), "").unwrap();
    let mut e = setup(
        t,
        lane("box", "not-run"),
        object! {"files"=>array!["a.test.mjs","b.test.mjs"],"list"=>object!{"directories"=>array!["data"],"recursive"=>recursive}},
    );
    e.wake_remote(true).unwrap();
    let first = result(&mut e, 0);
    assert_eq!(first.files[0].decision, Decision::Stale);
    until(|| {
        if let Some(b) = pump(&mut e, 0) {
            assert_eq!(b.files[0].file.path, "a.test.mjs");
        }
        !lanes::held(t).is_empty()
    });
    e
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_grown_listing_must_stand_through_every_pass() {
    for (n, case) in ["stood", "reverted", "between", "recursive"]
        .into_iter()
        .enumerate()
    {
        let t = Scratch::new(&format!("held{n}"));
        let recursive = if case == "recursive" {
            array!["data"]
        } else {
            array![]
        };
        let mut e = held_reader(&t, recursive);
        let file = "b.test.mjs";
        let sent = e
            .status()
            .files
            .into_iter()
            .find(|f| f.file.path == file)
            .unwrap()
            .key;
        if matches!(case, "reverted" | "between") {
            t.write("data/new", "new");
            if case == "between" {
                let before = e.ledger().epoch();
                e.reconcile();
                until(|| {
                    pump(&mut e, 0);
                    e.ledger().epoch() > before
                });
            }
            fs::remove_file(t.0.join("repo/data/new")).unwrap();
        }
        lanes::release(&t, file);
        let mut b = result(&mut e, 0);
        while b.files[0].file.path != file {
            b = result(&mut e, 0);
        }
        let f = &b.files[0];
        assert_eq!(
            f.decision == Decision::Accepted,
            case == "stood",
            "{case}: {f:?}"
        );
        if case == "stood" {
            assert_ne!(sent, f.key);
        }
        e.shutdown().unwrap();
    }
}

/// Lose the machine while B runs. Only a fresh execution on the reconnected
/// peer may count, not the result of the lost run.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_lost_guest_must_prove_the_grown_reader_again() {
    let t = Scratch::new("guest-lost");
    let mut e = held_reader(&t, array![]);
    let file = "b.test.mjs";
    let first = lanes::held(&t);
    fs::write(t.0.join("fails"), file).unwrap();
    lanes::kill(&first[0].0);
    until(|| {
        if let Some(b) = pump(&mut e, 0) {
            assert!(
                b.files
                    .iter()
                    .all(|f| f.file.path != file || f.decision != Decision::Accepted),
                "{b:?}"
            );
        }
        lanes::held(&t)
            .iter()
            .any(|(pid, p)| p == file && *pid != first[0].0)
    });
    lanes::release(&t, file);
    let b = result(&mut e, 0);
    let f = &b.files[0];
    assert_eq!(f.file.path, file);
    assert_eq!(f.decision, Decision::Accepted, "{b:?}");
    assert_eq!(f.states[0].outcome, Outcome::Fail);
    e.shutdown().unwrap();
}
