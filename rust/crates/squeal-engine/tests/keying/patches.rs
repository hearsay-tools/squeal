use super::*;
use squeal_wire::runner::Change;
use std::{fs, os::unix::fs::symlink, time::SystemTime};

// Only app reads this install. Neither project explicitly reads the listings.
fn projects() -> Fixture {
    let mut t = Fixture::new();
    t.write("work/app/bun.lock", "lock");
    t.environments[0].root = Some("work/app".into());
    t.add_project("peer", "vitest", t.producers[0].1.clone());
    t.add("a", &[]);
    t.add("b", &[]);
    t.closures[1].test_file.project = "peer".into();
    t
}

#[test]
fn unnumbered_listing_alone_can_move_root_parent_or_nested_patch_membership() {
    for (listing, affected) in [
        ("./", true),
        ("work/", true),
        ("store/", true),
        ("store/target/", true),
        ("store/target/nested/", true),
        ("store/target-sibling/", false),
    ] {
        let mut t = projects();
        let root = t.env.root().to_owned();
        fs::create_dir_all(root.join("store/target/nested")).unwrap();
        fs::create_dir(root.join("store/target-sibling")).unwrap();
        symlink("../../redirect", root.join("work/app/patches")).unwrap();
        symlink(root.join("store/target"), root.join("redirect")).unwrap();
        t.listing.name(&mut t.ledger, listing).unwrap();
        t.pass();
        let index = t.index();
        fs::create_dir(root.join(listing).join("empty")).unwrap();
        let pass = t.stage();
        assert_eq!(pass.moved(), [listing]);
        assert!(pass.revision().number().is_none());
        let impact = index.impact(&t.ledger, &pass).unwrap();
        assert!(impact.listing_readers.is_empty());
        assert_eq!(
            impact.affected,
            if affected { vec![file("a")] } else { vec![] },
            "{listing}"
        );
    }
}

#[test]
fn interrupted_walk_bars_only_its_project_on_any_delta_but_not_on_reconcile() {
    for blocked_by_file in [false, true] {
        let mut t = projects();
        let root = t.env.root().to_owned();
        // The unresolved suffix is on the outer link, not the missing hop.
        symlink("../../redirect/route", root.join("work/app/patches")).unwrap();
        symlink("missing", root.join("redirect")).unwrap();
        if blocked_by_file {
            t.write("missing", "not a directory");
        }
        t.write("other/member", "data");
        fs::create_dir(root.join("observed")).unwrap();
        t.listing.name(&mut t.ledger, "observed/").unwrap();
        t.pass();
        let index = t.index();
        let pass = t.stage();
        assert!(index.impact(&t.ledger, &pass).unwrap().affected.is_empty());
        t.accept(pass);
        fs::File::open(root.join("other/member"))
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH)
            .unwrap();
        let pass = t.stage();
        assert_eq!(pass.revision().touched(), [t.id("other/member")]);
        assert_eq!(
            index.impact(&t.ledger, &pass).unwrap().affected,
            [file("a")]
        );
        t.accept(pass);
        fs::create_dir(root.join("observed/new")).unwrap();
        let pass = t.stage();
        assert_eq!(pass.moved(), ["observed/"]);
        assert_eq!(
            index.impact(&t.ledger, &pass).unwrap().affected,
            [file("a")]
        );
        t.accept(pass);
        t.write("other/member", "new");
        let pass = t.stage();
        assert_eq!(
            index.impact(&t.ledger, &pass).unwrap().affected,
            [file("a")]
        );
    }
}

#[test]
fn patch_aliases_match_both_sides_of_changes_and_touches() {
    let mut t = projects();
    let root = t.env.root().to_owned();
    t.write(".gitignore", "store/target/*\n");
    t.write("store/target/flag.patch", "n");
    fs::create_dir(root.join("work/app/patches")).unwrap();
    symlink("../../../redirect", root.join("work/app/patches/linked")).unwrap();
    symlink(root.join("store/target"), root.join("redirect")).unwrap();
    t.pass();
    let mut index = t.index();
    let original = t.key(&index, "a").to_owned();
    let patch = root.join("store/target/flag.patch");
    let peer = root.join("store/peer");
    let mut observe = |expected: Option<Change>, affected: bool| {
        let pass = t.stage();
        assert!(pass.moved().is_empty());
        let impact = index.impact(&t.ledger, &pass).unwrap();
        let mut invalidations = impact
            .invalidations
            .iter()
            .map(|p| (p.path.as_str(), p.kind));
        assert_eq!(
            invalidations.next(),
            expected.map(|kind| ("store/peer", kind))
        );
        assert_eq!(invalidations.next(), None);
        assert_eq!(
            impact.affected,
            if affected { vec![file("a")] } else { vec![] }
        );
        t.accept(pass);
        index = t.index();
        t.key(&index, "a").to_owned()
    };
    // One link at selection. Only the staged inode matches on addition.
    fs::hard_link(&patch, &peer).unwrap();
    assert_eq!(observe(Some(Change::Add), true), original);
    assert_eq!(observe(None, false), original);
    fs::File::open(&peer)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH)
        .unwrap();
    assert_eq!(observe(Some(Change::Touch), true), original);
    fs::write(&peer, "y").unwrap();
    assert_ne!(observe(Some(Change::Change), true), original);
    fs::write(&patch, "n").unwrap();
    assert_eq!(observe(Some(Change::Change), true), original);
    // Same bytes, different inodes. Only the previous record matches.
    let replacement = root.join("store/target/replacement");
    fs::write(&replacement, "n").unwrap();
    fs::rename(&replacement, &peer).unwrap();
    assert_eq!(observe(Some(Change::Touch), true), original);
    fs::write(&peer, "y").unwrap();
    assert_eq!(observe(Some(Change::Change), false), original);
    fs::remove_file(&peer).unwrap();
    fs::hard_link(&patch, &peer).unwrap();
    assert_eq!(observe(Some(Change::Change), true), original);
    fs::remove_file(&peer).unwrap();
    assert_eq!(observe(Some(Change::Delete), true), original);
    assert_eq!(observe(None, false), original);
}

#[test]
fn patch_walk_tracks_links_targets_and_membership_but_not_siblings() {
    let mut t = Fixture::new();
    t.add("a", &[]);
    t.write("bun.lock", "lock");
    let root = t.env.root().to_owned();
    fs::create_dir_all(root.join("store/empty")).unwrap();
    fs::create_dir(root.join("patches")).unwrap();
    symlink("../redirect", root.join("patches/linked")).unwrap();
    symlink("store/empty/.", root.join("redirect")).unwrap();
    symlink("../store/file", root.join("patches/file")).unwrap();
    t.pass();
    let first = t.index();
    t.write("store/unrelated", "none");
    let p = t.stage();
    assert!(first.impact(&t.ledger, &p).unwrap().affected.is_empty());
    t.accept(p);
    for name in ["store/file", "store/empty/nested/member"] {
        let before = t.index();
        t.write(name, "patch");
        let p = t.stage();
        assert_eq!(before.impact(&t.ledger, &p).unwrap().affected, [file("a")]);
        t.accept(p);
        let after = t.index();
        assert_ne!(t.key(&before, "a"), t.key(&after, "a"));
    }
    let before = t.index();
    fs::remove_file(root.join("redirect")).unwrap();
    symlink(root.join("store/empty"), root.join("redirect")).unwrap();
    let p = t.stage();
    assert_eq!(before.impact(&t.ledger, &p).unwrap().affected, [file("a")]);
    t.accept(p);
    let after = t.index();
    assert_eq!(t.key(&before, "a"), t.key(&after, "a"));
}

#[test]
fn new_link_replacing_parent_of_an_empty_patch_target_is_a_barrier() {
    let mut t = Fixture::new();
    t.add("a", &[]);
    t.write("bun.lock", "lock");
    let root = t.env.root().to_owned();
    fs::create_dir_all(root.join("store/empty")).unwrap();
    symlink("store/empty", root.join("patches")).unwrap();
    t.write("elsewhere/empty/one.patch", "yes");
    t.pass();
    let before = t.index();
    fs::rename(root.join("store"), root.join("parked")).unwrap();
    symlink("elsewhere", root.join("store")).unwrap();
    let pass = t.stage();
    assert_eq!(
        before.impact(&t.ledger, &pass).unwrap().affected,
        [file("a")]
    );
    t.accept(pass);
    let after = t.index();
    assert_ne!(t.key(&before, "a"), t.key(&after, "a"));
}
