//! 032-1413. The next daemon of a worktree knows which walks it has made before.
use super::*;

/// This worktree's first daemon has made or confirmed all walks, and ended.
fn ended(t: &Scratch, store: &Arc<Store>) -> (BTreeMap<String, String>, Said) {
    let (keys, said) = ended_once(t, store);
    said.has("6 of 6 marked as made here");
    (keys, said)
}
fn ended_once(t: &Scratch, store: &Arc<Store>) -> (BTreeMap<String, String>, Said) {
    let (mut e, said) = start(t, Some(store));
    let keys = confirmed(&mut e);
    // Not only at the rest: a daemon can end before.
    until_in(10, || {
        pump(&mut e, 0);
        said.all().iter().any(|line| line.contains("as made here"))
    });
    e.shutdown().unwrap();
    (keys, said)
}

/// The next one asks its runner for no walk.
#[track_caller]
fn knows(t: &Scratch, store: &Arc<Store>) -> BTreeMap<String, String> {
    let (mut e, said) = start(t, Some(store));
    until_in(30, || {
        pump(&mut e, 0);
        assert_eq!(e.unconfirmed(), 0);
        e.status().ready
    });
    let keys = settled(&mut e);
    said.has("6 taken over from other worktrees, 0 refused, 0 always made here; 0 made here");
    said.has("6 of those taken over were made here before");
    assert!(e.quiet().unwrap(), "nothing is left to confirm");
    e.shutdown().unwrap();
    assert!(
        !said.all().iter().any(|line| line.contains("confirmed")),
        "{:?}",
        said.all()
    );
    keys
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_second_daemon_asks_for_no_walk_again() {
    let store = Arc::new(Store::default());
    let (a, b) = (plain("marks-first"), plain("marks-second"));
    let (keys, said) = ended(&a, &store);
    said.has("6 of 6 stored for other worktrees");
    assert_eq!(knows(&a, &store), keys);
    // The other one has not made them yet, and what it confirms it knows then.
    let had = store.rows.lock().unwrap().len();
    let (other, said) = ended(&b, &store);
    said.has("6 taken over from other worktrees");
    said.has("0 of those taken over were made here before");
    said.has("6 the same, 0 not");
    assert_eq!(store.rows.lock().unwrap().len(), had, "they are stored");
    assert_eq!(knows(&b, &store), other);
    assert_eq!(knows(&a, &store), keys);
}

/// Of a project with an alias each daemon asks for all of them again.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_project_with_an_alias_has_no_marks() {
    let (t, store) = (worktree("marks-alias"), Arc::new(Store::default()));
    for taken in [0, 6] {
        let (mut e, said) = start(&t, Some(&store));
        confirmed(&mut e);
        until_in(10, || {
            pump(&mut e, 0);
            said.all().iter().any(|line| line.contains("as made here"))
        });
        e.shutdown().unwrap();
        said.has(&format!("{taken} taken over from other worktrees"));
        said.has("0 of those taken over were made here before");
        said.has("0 of 6 marked as made here");
    }
}

/// Vitest is the same by the lockfile, but not by its manifest.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_package_that_changed_meanwhile_has_every_walk_confirmed() {
    let (t, store) = (plain("marks-vitest"), Arc::new(Store::default()));
    let (keys, _) = ended(&t, &store);
    let manifest = t.0.join("repo/node_modules/vitest/package.json");
    let text = fs::read_to_string(&manifest).unwrap();
    // It is a hard link to the one of this repository.
    fs::remove_file(&manifest).unwrap();
    fs::write(&manifest, text + "\n").unwrap();
    let (again, said) = ended(&t, &store);
    said.has("6 taken over from other worktrees");
    said.has("0 of those taken over were made here before");
    said.has("6 the same, 0 not");
    assert_eq!(again, keys);
    assert_eq!(knows(&t, &store), keys);
}

/// It names another module, and nothing but the daemon that ended knows that.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_that_no_daemon_saw_is_walked() {
    let (t, store) = (plain("marks-edit"), Arc::new(Store::default()));
    ended(&t, &store);
    t.write("src/new.mjs", "export default 2;");
    t.write(
        "src/s0.mjs",
        "import all from './new.mjs';export default all;",
    );
    let (mut e, said) = start(&t, Some(&store));
    let keys = confirmed(&mut e);
    said.has("5 taken over from other worktrees, 1 refused, 0 always made here; 1 made here");
    said.has("5 of those taken over were made here before");
    e.shutdown().unwrap();
    assert_eq!(keys, alone(&t));
}

/// A list in the store that is not the one which was made here: it is
/// confirmed, found to be another, and made again. Then the marks of the others
/// prove nothing either.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_list_that_changed_in_the_store_is_found() {
    let (t, store) = (plain("marks-list"), Arc::new(Store::default()));
    let (keys, _) = ended(&t, &store);
    for (_, _, walk) in store.rows.lock().unwrap().iter_mut() {
        if walk.test_file.path == "t0.test.mjs" {
            // Its paths stay, so it stands here.
            let modules = walk.imports.as_mut().unwrap();
            modules.retain(|i| &*i.path != "src/all.mjs");
        }
    }
    let (mut e, said) = start(&t, Some(&store));
    let again = confirmed(&mut e);
    said.has("6 taken over from other worktrees");
    said.has("5 of those taken over were made here before");
    said.has("the one of t0.test.mjs is another here");
    said.has("so 5 more that were taken over are made here too");
    e.shutdown().unwrap();
    assert_eq!(again, keys);
}

/// What a status reads meanwhile (032-1425): a list that counted as confirmed does
/// not any more, and the number that moves with it says so.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_confirmed_list_that_turns_back_is_told() {
    let (t, store) = (plain("marks-back"), Arc::new(Store::default()));
    ended(&t, &store);
    for (_, _, walk) in store.rows.lock().unwrap().iter_mut() {
        if walk.test_file.path == "t0.test.mjs" {
            let modules = walk.imports.as_mut().unwrap();
            modules.retain(|i| &*i.path != "src/all.mjs");
        }
    }
    let (mut e, _) = start(&t, Some(&store));
    let mut seen = vec![];
    until_in(30, || {
        pump(&mut e, 0);
        let c = e.control();
        let now = (c.unconfirmed, c.walks_taken);
        if c.ready && seen.last() != Some(&now) {
            seen.push(now);
        }
        seen.len() > 1 && now.0 == 0
    });
    e.shutdown().unwrap();
    let back = seen.windows(2).find(|w| w[1].0 > w[0].0);
    let back = back.unwrap_or_else(|| panic!("{seen:?}"));
    assert_eq!(back[0].0, 1, "{seen:?}");
    assert!(back[1].1 > back[0].1, "{seen:?}");
}

/// Two worktrees that nothing we compare tells apart: the second one has put its
/// lists in the place of those that the first one made. Those three were led to
/// another file than their text names, so they have no mark in either.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_list_of_another_worktree_in_its_place_is_not_believed() {
    let store = Arc::new(Store::default());
    let (a, b) = (picks("marks-one", "one"), picks("marks-two", "two"));
    no_alias(&a);
    no_alias(&b);
    let (one, said) = ended_once(&a, &store);
    said.has("3 of 6 marked as made here");
    let (two, _) = ended_once(&b, &store);
    assert_ne!(one, two);
    let (mut e, said) = start(&a, Some(&store));
    let again = confirmed(&mut e);
    said.has("6 taken over from other worktrees");
    said.has("3 of those taken over were made here before");
    corrected(&said);
    e.shutdown().unwrap();
    assert_eq!(again, one);
}
