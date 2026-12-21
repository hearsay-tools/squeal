//! 032-426: a same-scope lease of a worktree that a native clone daemon
//! serves is held while that daemon has the root registered, even when the
//! legacy lock alone would fall back to the TTL. Real registrations
//! through the shipping hook, an isolated HOME/XDG and registry, and a fake
//! command provider that only logs a release.
mod host;
use host::*;
use squeal_presence::{Probes, System};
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
    let [first, second] = [&main, &sibling].map(|root| {
        let id = worktree_id_for(root).unwrap();
        legacy.join(format!("{id}.sqlite"))
    });
    let locks = names(&legacy);
    for lock in [&first, &second] {
        assert!(lock.is_file());
        assert!(!System.lock_free(lock));
    }
    let rows = vec![
        slot(&main, 0, FRESH),
        slot(&sibling, 1, FRESH),
        guest(&main, "cmd:main", FRESH),
        guest(&sibling, "cmd:sibling", FRESH),
        // A live native owner whose heartbeat is older than the TTL: a live
        // daemon is never raced for its machine (026-45).
        guest(&main, "cmd:old", STALE),
    ];
    host.write(rows.clone());
    let state = main.join(".git/squeal");
    let files = names(&state);
    let all_held = vec![
        pair("slot:local:0", true),
        pair("slot:local:1", true),
        pair("cmd:main", true),
        pair("cmd:sibling", true),
        pair("cmd:old", true),
    ];
    assert_eq!(host.held(&host.home), all_held);
    // Another runtime directory finds no socket; the clone's lifetime lock is
    // still held, so the heartbeat decides: fresh ones hold, the old one not.
    let elsewhere = host.home.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    fs::set_permissions(&elsewhere, fs::Permissions::from_mode(0o700)).unwrap();
    let mut by_ttl = all_held.clone();
    by_ttl[4].1 = false;
    assert_eq!(host.held(&elsewhere), by_ttl);
    // Only the client's private socket directory, as every native client makes.
    assert_eq!(names(&elsewhere), ["squeal"]);
    assert!(names(&elsewhere.join("squeal")).is_empty());
    host.prune();
    assert_eq!(leases(&host.rows()), leases(&rows));
    assert_eq!(host.released(), "");
    assert_eq!(names(&legacy), locks);
    assert!(!System.lock_free(&first));
    assert!(!System.lock_free(&second));
    assert_eq!(names(&state), files);

    // The main worktree departs while its sibling keeps the clone daemon live.
    host.stop(&main);
    assert!(System.lock_free(&first));
    assert!(!System.lock_free(&second));
    assert!(host.registered(&sibling));
    assert_eq!(
        host.held(&host.home),
        vec![
            pair("slot:local:0", false),
            pair("slot:local:1", true),
            pair("cmd:main", false),
            pair("cmd:sibling", true),
            pair("cmd:old", false),
        ]
    );
    host.prune();
    let mut released: Vec<_> = host.released().lines().map(String::from).collect();
    released.sort();
    assert_eq!(released, ["release:main", "release:old"]);
    assert_eq!(leases(&host.rows()), leases([&rows[1], &rows[3]]));

    // The last root departs and the clone daemon exits: no socket, both
    // clone locks free, so even a fresh heartbeat is released.
    host.stop(&sibling);
    host.roots.clear();
    host.idle();
    assert!(System.lock_free(&second));
    // `squeal stop` left its marks; from here only the probes run.
    let files = names(&state);
    assert_eq!(
        host.held(&host.home),
        vec![pair("slot:local:1", false), pair("cmd:sibling", false)]
    );
    host.prune();
    assert!(host.released().ends_with("release:sibling\n"));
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

#[test]
fn a_stable_only_clone_is_reclaimed_but_a_partial_native_start_is_not() {
    let host = Host::new();
    let [stable, partial, odd] = ["stable", "partial", "odd"].map(|n| host.home.join(n));
    for root in [&stable, &partial, &odd] {
        stable_clone(&host, root);
    }
    // A native start between its two lock files, and locks that are not files.
    fs::write(partial.join(".git/squeal/daemon-lifetime.lock"), "").unwrap();
    for name in ["daemon-launch.lock", "daemon-lifetime.lock"] {
        std::os::unix::fs::symlink(
            host.home.join("elsewhere"),
            odd.join(".git/squeal").join(name),
        )
        .unwrap();
    }
    let files = [&stable, &partial, &odd].map(|r| names(&r.join(".git/squeal")));
    host.write(vec![
        slot(&stable, 0, FRESH),
        slot(&partial, 1, FRESH),
        slot(&odd, 2, FRESH),
        private(&stable, "cmd:stable"),
        private(&partial, "cmd:partial"),
        private(&odd, "cmd:odd"),
    ]);
    assert_eq!(
        host.held(&host.home),
        vec![
            pair("slot:local:0", false),
            pair("slot:local:1", true),
            pair("slot:local:2", true),
        ]
    );
    let out = host.prune();
    assert_eq!(host.released(), "release:stable\n");
    for id in ["cmd:partial", "cmd:odd"] {
        assert!(
            out.contains(&format!("kept {id} (command)"))
                && out.contains("its worktree's daemon could not be read"),
            "{out}"
        );
    }
    let left: Vec<_> = host.rows().iter().map(|r| r["id"].clone()).collect();
    assert_eq!(
        left,
        ["slot:local:1", "slot:local:2", "cmd:partial", "cmd:odd"]
    );
    assert_eq!(
        files,
        [&stable, &partial, &odd].map(|r| names(&r.join(".git/squeal")))
    );
}
