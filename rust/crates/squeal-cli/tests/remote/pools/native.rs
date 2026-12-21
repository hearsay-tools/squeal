//! 032-426: a same-scope lease of a worktree that a native clone daemon
//! serves is held while that daemon has the root registered, though native
//! writes no legacy heartbeat row or per-worktree lock. Real registrations
//! through the shipping hook, an isolated HOME/XDG and registry, and a fake
//! command provider that only logs a release.
mod host;
use host::*;
use squeal_store::layout::worktree_id_for;
use std::{fs, os::unix::fs::PermissionsExt};

#[test]
fn native_registrations_hold_their_leases_until_the_owner_departs() {
    let mut host = Host::new();
    host.clone();
    let main = host.root.clone();
    let sibling = host.sibling("sibling");
    host.register(&main);
    host.register(&sibling);
    let legacy = main.join(".git/squeal/locks");
    for root in [&main, &sibling] {
        let id = worktree_id_for(root).unwrap();
        assert!(!legacy.join(format!("{id}.sqlite")).exists());
    }
    let rows = vec![
        slot(&main, 0, FRESH),
        slot(&sibling, 1, FRESH),
        guest(&main, "cmd:main", FRESH),
        guest(&sibling, "cmd:sibling", FRESH),
    ];
    host.write(rows.clone());
    let state = main.join(".git/squeal");
    let files = names(&state);
    let all_held = vec![
        pair("slot:local:0", true),
        pair("slot:local:1", true),
        pair("cmd:main", true),
        pair("cmd:sibling", true),
    ];
    assert_eq!(host.held(&host.home), all_held);
    // Another runtime directory finds no socket; the clone's lifetime lock is
    // still held, so the fresh heartbeat decides.
    let elsewhere = host.home.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    fs::set_permissions(&elsewhere, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(host.held(&elsewhere), all_held);
    // Only the client's private socket directory, as every native client makes.
    assert_eq!(names(&elsewhere), ["squeal"]);
    assert!(names(&elsewhere.join("squeal")).is_empty());
    host.prune();
    assert_eq!(leases(&host.rows()), leases(&rows));
    assert_eq!(host.released(), "");
    assert!(!legacy.exists());
    assert_eq!(names(&state), files);

    // The main worktree departs while its sibling keeps the clone daemon live.
    host.stop(&main);
    assert!(host.registered(&sibling));
    assert_eq!(
        host.held(&host.home),
        vec![
            pair("slot:local:0", false),
            pair("slot:local:1", true),
            pair("cmd:main", false),
            pair("cmd:sibling", true),
        ]
    );
    host.prune();
    assert_eq!(host.released(), "release:main\n");
    assert_eq!(leases(&host.rows()), leases([&rows[1], &rows[3]]));

    // The last root departs and the clone daemon exits: no socket, both
    // clone locks free, so even a fresh heartbeat is released.
    host.stop(&sibling);
    host.roots.clear();
    host.idle();
    // `squeal stop` left its marks; from here only the probes run.
    let files = names(&state);
    assert_eq!(
        host.held(&host.home),
        vec![pair("slot:local:1", false), pair("cmd:sibling", false)]
    );
    host.prune();
    assert_eq!(host.released(), "release:main\nrelease:sibling\n");
    assert!(host.rows().is_empty());
    assert_eq!(names(&state), files);
}

#[test]
fn an_unlocatable_root_keeps_a_fresh_lease_and_loses_a_stale_one() {
    let host = Host::new();
    let gone = host.home.join("gone");
    // A clone no daemon ever served, and a directory no clone checks out:
    // both owners are confirmed absent, so a fresh heartbeat is no hold.
    host.clone();
    let plain = host.home.join("plain");
    fs::create_dir(&plain).unwrap();
    let rows = vec![
        slot(&gone, 0, FRESH),
        slot(&host.home.join("gone-too"), 1, STALE),
        slot(&host.root, 2, FRESH),
        slot(&plain, 3, FRESH),
        guest(&gone, "cmd:fresh", FRESH),
        guest(&host.home.join("gone-too"), "cmd:stale", STALE),
    ];
    host.write(rows.clone());
    assert_eq!(
        host.held(&host.home),
        vec![
            pair("slot:local:0", true),
            pair("slot:local:1", false),
            pair("slot:local:2", false),
            pair("slot:local:3", false),
            pair("cmd:fresh", true),
            pair("cmd:stale", false),
        ]
    );
    host.prune();
    assert_eq!(host.released(), "release:stale\n");
    assert_eq!(leases(&host.rows()), leases([&rows[0], &rows[4]]));
    assert!(!gone.exists());
    assert!(!host.root.join(".git/squeal").exists());
    assert!(names(&plain).is_empty());
}
