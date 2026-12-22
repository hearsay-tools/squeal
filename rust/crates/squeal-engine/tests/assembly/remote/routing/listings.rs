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
