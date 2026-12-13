use super::*;
use squeal_wire::runner::Environment;
use std::{fs, os::unix::fs::symlink, time::SystemTime};

// Only app reads this install. Neither project explicitly reads the listings.
fn projects() -> Fixture {
    let mut t = Fixture::new();
    t.write("work/app/bun.lock", "lock");
    t.environments[0].root = Some("work/app".into());
    let mut runner = t.environments[0].runner.clone();
    runner.project = "peer".into();
    t.environments.push(Environment {
        runner,
        root: None,
        observed_loads: false,
        packages: None,
        imports: None,
        roots: None,
    });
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
