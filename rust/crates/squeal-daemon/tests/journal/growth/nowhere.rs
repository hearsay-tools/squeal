//! 032-1220. A run of the other worktree asks for a name that is nowhere here.
//! The key that this took stands, so the store gets it back without a listing.
use super::*;

/// Both worktrees, each with a result for each file.
fn trees<'a>(repo: &'a Repo, peer: &'a Path) -> (Tree<'a>, Tree<'a>) {
    let tree = |root, name: &str| {
        let j = repo.at(root, name);
        let mut tree = Tree { repo, root, j };
        tree.current();
        tree
    };
    (tree(repo.root.as_path(), "producer"), tree(peer, "idle"))
}

fn asked(producer: &mut Tree<'_>, n: usize) {
    assert_eq!(producer.edit("x.test.mjs", &asks(n)), ["x.test.mjs"]);
    producer.current();
}

fn runs(repo: &Repo) -> i64 {
    repo.read(|tx| tx.query_row("SELECT count(*) FROM runs", [], |r| r.get(0)))
}

/// Whether a restart will look for this name, before it knows any news.
fn held(tree: &Tree<'_>, name: &str) -> bool {
    let key = format!("dev.ledger.{}.exact", tree.id());
    let names: String = tree
        .repo
        .read(|tx| tx.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0)));
    let hex: String = name.bytes().map(|b| format!("{b:02x}")).collect();
    names.split([':', ',']).any(|n| n == hex)
}

/// Until the store is to hold the keys again.
fn kept(tree: &mut Tree<'_>) {
    drive(&mut tree.j, |j| {
        if let Some((_, write)) = j.engine().pending() {
            assert!(matches!(write, Write::Kept(..)), "a listing");
            return true;
        }
        false
    });
}

/// A start lists all files again, and finds the same lists.
fn restarted<'a>(mut tree: Tree<'a>, name: &str) -> Tree<'a> {
    let lists = tree.lists();
    tree.j.retire().unwrap();
    tree.j = tree.repo.at(tree.root, name);
    tree.current();
    tree.listed(&lists);
    tree
}

/// It has another key than `old` after the news, and the one of a restart.
fn settled(mut idle: Tree<'_>, old: &BTreeMap<String, String>, name: &str) {
    idle.current();
    idle.proven();
    let new = idle.keys();
    let changed = new.iter().filter(|(file, key)| old[*file] != **key);
    assert_eq!(changed.count(), 1);
    let idle = restarted(idle, name);
    assert_eq!(idle.keys(), new);
    idle.j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_name_that_is_nowhere_here_costs_no_listing_and_no_run() {
    let repo = repo();
    let peer = repo.linked();
    let (mut producer, mut idle) = trees(&repo, &peer);
    let keys = idle.keys();
    for n in 0..3 {
        asked(&mut producer, n);
        assert_eq!(idle.without_key(), ["x.test.mjs"]);
        let ran = runs(&repo);
        let before = classified(&idle.id());
        kept(&mut idle);
        let name = format!("none{n}/file.mjs");
        assert!(!held(&idle, &name));
        commit(&mut idle.j);
        assert!(held(&idle, &name));
        assert!(idle.without_key().is_empty(), "{n}");
        assert!(idle.lists()["x.test.mjs"].contains(&name), "{n}");
        assert_eq!(classified(&idle.id()) - before, 1, "{n}");
        idle.proven();
        assert!(idle.j.engine().control().ready);
        assert_eq!(idle.keys(), keys);
        idle.current();
        assert_eq!(runs(&repo), ran);
    }
    // After a restart it still looks for the names, those of the past too.
    let idle = restarted(idle, "between");
    assert_eq!(idle.keys(), keys);
    idle.j.retire().unwrap();
    fs::create_dir(peer.join("none1")).unwrap();
    fs::write(peer.join("none1/file.mjs"), "export default 1;").unwrap();
    let idle = Tree {
        j: repo.at(&peer, "again"),
        ..idle
    };
    producer.j.retire().unwrap();
    settled(idle, &keys, "once more");
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_name_that_comes_later_takes_the_key() {
    // The same keys go as after a listing that knows the name.
    let taken = [false, true].map(|listed| {
        let repo = repo();
        let peer = repo.linked();
        let (mut producer, mut idle) = trees(&repo, &peer);
        let keys = idle.keys();
        asked(&mut producer, 1);
        kept(&mut idle);
        commit(&mut idle.j);
        if listed {
            idle.j.engine_mut().reconcile();
            drive(&mut idle.j, |j| j.engine().control().ready);
            assert_eq!(idle.keys(), keys);
        }
        fs::create_dir(peer.join("none1")).unwrap();
        let taken = idle.edit("none1/file.mjs", "export default 1;");
        assert!(taken.iter().any(|file| file == "x.test.mjs"));
        producer.j.retire().unwrap();
        settled(idle, &keys, "again");
        taken
    });
    assert_eq!(taken[0], taken[1]);
}

/// Between the look and the write: the name, or more news.
#[test]
#[ignore = "requires paired Node executables"]
fn a_key_that_does_not_stand_any_more_is_not_written() {
    for come in ["name", "news", "nowhere"] {
        let repo = repo();
        let peer = repo.linked();
        fs::write(peer.join("m1.cjs"), "module.exports = 2;").unwrap();
        let (mut producer, mut idle) = trees(&repo, &peer);
        let keys = idle.keys();
        asked(&mut producer, 1);
        kept(&mut idle);
        match come {
            "name" => {
                fs::create_dir(peer.join("none1")).unwrap();
                fs::write(peer.join("none1/file.mjs"), "export default 1;").unwrap();
            }
            "news" => {
                producer.edit("x.test.mjs", &reads(1));
                producer.current();
            }
            _ => asked(&mut producer, 2),
        }
        commit(&mut idle.j);
        assert_eq!(idle.without_key(), ["x.test.mjs"], "{come}");
        // Its list is right without a key too. Where the name came, a listing
        // follows, and nobody trusts the list of before.
        let lists = idle.lists();
        let list = lists.get("x.test.mjs");
        let grown = list.is_some_and(|list| list.contains("none1/file.mjs"));
        assert_eq!(grown, come != "name", "{come}");
        idle.proven();
        producer.j.retire().unwrap();
        if come == "nowhere" {
            idle.current();
            idle.proven();
            assert!(idle.without_key().is_empty());
            assert_eq!(idle.keys(), keys);
            let names = &idle.lists()["x.test.mjs"];
            assert!(names.contains("none1/") && names.contains("none2/"));
            restarted(idle, "again").j.retire().unwrap();
        } else {
            settled(idle, &keys, "again");
        }
    }
}
