//! 032-1021 beside 032-1220. What `HEAD` says is an input that no watch tells
//! of and no list has. It is never a name that is nowhere, and keys that have
//! it stand only as long as the branch is checked out.
use super::super::{git_entry::link, git_look::switch};
use super::*;

const HEAD: &str = ".git/HEAD";

/// On the branch `one`, as a main checkout or a linked worktree.
fn on_one(name: &str, linked: bool) -> Scratch {
    let t = worktree(name, "");
    switch(&t, "one");
    if linked {
        link(&t);
    }
    t
}

fn tell(e: &mut WorktreeEngine, paths: &[&str]) -> bool {
    let reads = evidence(e, paths, &[]);
    news(e, &reads)
}

/// The published key has what `HEAD` says.
fn reader(t: &Scratch) -> (WorktreeEngine, String) {
    let (mut e, _) = started(t);
    assert!(tell(&mut e, &[HEAD]));
    let key = settle(&mut e, 0).key;
    (e, key)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_head_says_is_never_a_name_that_is_nowhere() {
    let looks = |t: &Scratch, paths: &[&str], folders: &[&str], branch: &str| {
        let (mut e, before) = started(t);
        switch(t, branch);
        let reads = evidence(&e, paths, folders);
        assert!(news(&mut e, &reads));
        assert!(e.pending().is_none(), "{paths:?} {folders:?} {branch}");
        let seen = settle(&mut e, 0);
        assert_eq!(seen.kept, 0);
        assert_ne!(seen.key, before);
        assert_eq!(fresh(t, reads), (seen.key, seen.inputs));
        e.shutdown().unwrap();
        seen.looks
    };
    let file = looks(&on_one("head-file", false), &["src/one"], &[], "one");
    let cases: [(&[&str], &[&str]); 3] = [
        (&[HEAD], &[]),
        (&["src/none", HEAD], &[]),
        // Who lists it looks into it.
        (&[".git"], &[".git"]),
    ];
    for linked in [false, true] {
        for branch in ["one", "two"] {
            for (paths, folders) in cases {
                let t = on_one("head", linked);
                // No file that the ledger is to hold, which costs a look more.
                assert_eq!(
                    looks(&t, paths, folders, branch),
                    file,
                    "{linked} {branch} {paths:?} {folders:?}"
                );
            }
        }
    }
}

/// The store has no key, and the write that gives it back waits.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_checkout_before_the_write_leaves_no_key_of_the_other_branch() {
    for linked in [false, true] {
        let t = on_one("head-race", linked);
        let (mut e, before) = reader(&t);
        assert!(tell(&mut e, &["src/none"]));
        assert!(matches!(e.pending(), Some((_, Write::Kept(..)))));
        let stands = e.kept_absence();
        assert!(stands());
        switch(&t, "two");
        assert!(!stands(), "{linked}");
        // As the daemon does it then.
        let (token, _) = e.pending().unwrap();
        e.ack(token).unwrap();
        let file = e.status().files[0].file.clone();
        e.restore_keys(&[file], false).unwrap();
        let seen = settle(&mut e, 0);
        assert_eq!(seen.kept, 0);
        assert_ne!(seen.key, before);
        let whole = evidence(&e, &[HEAD, "src/none"], &[]);
        assert_eq!(fresh(&t, whole), (seen.key, seen.inputs));
        e.shutdown().unwrap();
    }
}

/// Only keys that have what `HEAD` says ask for it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_checkout_costs_the_other_tests_no_look() {
    let t = on_one("head-other", false);
    let (mut e, before) = started(&t);
    switch(&t, "two");
    assert!(tell(&mut e, &["src/none"]));
    let stands = e.kept_absence();
    switch(&t, "one");
    assert!(stands());
    let seen = settle(&mut e, 0);
    assert_eq!((seen.looks, seen.kept), (0, 1));
    assert_eq!(seen.key, before);
    e.shutdown().unwrap();
}

/// Nobody has seen the checkout yet, or the look has and the keys are to come.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn news_after_a_checkout_do_not_take_the_short_way() {
    for linked in [false, true] {
        for noticed in [false, true] {
            let t = on_one("head-late", linked);
            let (mut e, one) = reader(&t);
            // On the same branch they do, and the checkout is seen after it.
            assert!(tell(&mut e, &["src/none"]));
            let seen = settle(&mut e, 0);
            assert_eq!((seen.looks, seen.kept), (0, 1));
            assert_eq!(seen.key, one);
            assert_eq!(e.keyed_head().map(|h| &**h), Some("ref: refs/heads/one"));
            switch(&t, "two");
            if noticed {
                e.reconcile();
                until(|| {
                    e.step(0, 1000).unwrap();
                    let Some((token, write)) = e.pending() else {
                        return false;
                    };
                    assert!(matches!(write, Write::Revision(_)));
                    e.ack(token).unwrap();
                    true
                });
            }
            assert!(tell(&mut e, &["later/none"]));
            assert!(e.pending().is_none(), "{linked} {noticed}");
            let seen = settle(&mut e, 0);
            assert_eq!(seen.kept, 0);
            assert_ne!(seen.key, one);
            assert_eq!(e.keyed_head().map(|h| &**h), Some("ref: refs/heads/two"));
            let whole = evidence(&e, &[HEAD, "src/none", "later/none"], &[]);
            assert_eq!(fresh(&t, whole), (seen.key, seen.inputs));
            e.shutdown().unwrap();
        }
    }
}
