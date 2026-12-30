//! 032-1021 beside 032-1220. What `HEAD`, the config and the branch's ref file
//! say are inputs that no watch tells of and no list has. They are never names
//! that are nowhere, and keys that have them stand only as long as they say it.
use super::super::{
    git_entry::link,
    git_look::{commit, switch},
    scratch::git,
};
use super::*;

const HEAD: &str = ".git/HEAD";
const CONFIG: &str = ".git/config";
const ALL: [&str; 3] = [HEAD, CONFIG, ".git/HEAD^{commit}"];

type Moves = [(&'static str, fn(&Scratch)); 3];
/// Each changes one of `ALL`, and no file that a watch tells of.
const MOVES: Moves = [
    ("checkout", |t| switch(t, "two")),
    ("config", configure),
    ("commit", |t| commit(t, "next")),
];
fn configure(t: &Scratch) {
    git(t, &["config", "test.allowed", "no"]);
}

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

/// The published key has these.
fn reader(t: &Scratch, names: &[&str]) -> (WorktreeEngine, String) {
    let (mut e, _) = started(t);
    assert!(tell(&mut e, names));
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
    let cases: [(&[&str], &[&str]); 4] = [
        (&[HEAD], &[]),
        (&ALL, &[]),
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
        for (what, change) in MOVES {
            let t = on_one("head-race", linked);
            let (mut e, before) = reader(&t, &ALL);
            assert!(tell(&mut e, &["src/none"]));
            assert!(matches!(e.pending(), Some((_, Write::Kept(..)))));
            let stands = e.kept_stands();
            assert!(stands());
            change(&t);
            assert!(!stands(), "{linked} {what}");
            // As the daemon does it then.
            let (token, _) = e.pending().unwrap();
            e.ack(token).unwrap();
            let file = e.status().files[0].file.clone();
            e.restore_keys(&[file], false).unwrap();
            let seen = settle(&mut e, 0);
            assert_eq!(seen.kept, 0);
            assert_ne!(seen.key, before);
            let all = evidence(&e, &[&ALL[..], &["src/none"]].concat(), &[]);
            assert_eq!(fresh(&t, all), (seen.key, seen.inputs));
            e.shutdown().unwrap();
        }
    }
}

/// Only keys that have something of `.git` ask for it, and only for that.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_checkout_costs_the_other_tests_no_look() {
    let t = on_one("head-other", false);
    let (mut e, before) = started(&t);
    switch(&t, "two");
    assert!(tell(&mut e, &["src/none"]));
    let stands = e.kept_stands();
    switch(&t, "one");
    assert!(stands());
    let seen = settle(&mut e, 0);
    assert_eq!((seen.looks, seen.kept), (0, 1));
    assert_eq!(seen.key, before);
    e.shutdown().unwrap();
    let t = on_one("head-alone", false);
    let (mut e, before) = reader(&t, &[HEAD]);
    configure(&t);
    assert!(tell(&mut e, &["src/none"]));
    assert!(e.kept_stands()());
    let seen = settle(&mut e, 0);
    assert_eq!((seen.looks, seen.kept), (0, 1));
    assert_eq!(seen.key, before);
    e.shutdown().unwrap();
}

/// The copy of its list that the store keeps grows by such a name, and has the
/// names in `.git` where a plan has them.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_list_with_names_in_git_takes_one_that_is_nowhere() {
    for linked in [false, true] {
        let t = on_one("head-list", linked);
        let (mut e, _) = started(&t);
        let mut reads = Reads::default();
        assert!(tell(&mut e, &ALL));
        settle_with(&mut e, 0, &mut reads);
        let new = [".a/none", "src/none"];
        assert!(tell(&mut e, &new));
        let seen = settle_with(&mut e, 0, &mut reads);
        assert_eq!((seen.looks, seen.kept), (0, 1), "{linked}");
        let all = evidence(&e, &[&ALL[..], &new].concat(), &[]);
        assert_eq!(whole(&t, all), (seen.key, reads.told(&e)));
        e.shutdown().unwrap();
    }
}

/// Nobody has seen the checkout yet, or the look has and the keys are to come.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn news_after_a_checkout_do_not_take_the_short_way() {
    for linked in [false, true] {
        for (noticed, (what, change)) in [false, true].iter().flat_map(|n| MOVES.map(|m| (*n, m))) {
            let t = on_one("head-late", linked);
            let (mut e, one) = reader(&t, &ALL);
            // On the same branch they do, and the checkout is seen after it.
            assert!(tell(&mut e, &["src/none"]));
            let seen = settle(&mut e, 0);
            assert_eq!((seen.looks, seen.kept), (0, 1));
            assert_eq!(seen.key, one);
            assert!(e.keyed_git().unwrap().stands(&t.0.join("repo")));
            change(&t);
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
            assert!(e.pending().is_none(), "{linked} {noticed} {what}");
            let seen = settle(&mut e, 0);
            assert_eq!(seen.kept, 0);
            assert_ne!(seen.key, one);
            assert!(e.keyed_git().unwrap().stands(&t.0.join("repo")));
            let all = evidence(&e, &[&ALL[..], &["src/none", "later/none"]].concat(), &[]);
            assert_eq!(fresh(&t, all), (seen.key, seen.inputs));
            e.shutdown().unwrap();
        }
    }
}
