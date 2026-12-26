//! 032-783. The last daemon recorded an edit and ended before its tests had run.
//! The files are as it saw them, so the next one finds no change. What it does
//! find is the revision in the store, and which files were left waiting.
use super::{
    start_cut::{Bed, TESTS, edited, repo, test},
    *,
};
use squeal_engine::assembly::Unanswered;
use squeal_scheduler::Kind;
use squeal_store::repos::TestFileRef;

fn revision(revision: i64, listed: bool, paths: &[&str]) -> Unanswered {
    let paths = paths.iter().map(|p| p.as_bytes().to_vec()).collect();
    Unanswered {
        revision,
        listed,
        paths,
    }
}
fn module(n: usize) -> String {
    format!("m{n:02}.mjs")
}
fn edit(t: &Scratch, path: &str) {
    let old = fs::read_to_string(t.0.join("repo").join(path)).unwrap();
    t.write(path, &format!("{old}\n"));
}

/// Every test has passed. Then each edit is recorded, and none is listed.
fn left(t: &Scratch, edits: &[Vec<String>]) -> Seed {
    let (mut b, _) = edited(t, super::start_cut::When::Up, || {
        t.write("core.mjs", "export default 2;")
    });
    for paths in edits {
        let next = b.e.ledger().number() + 1;
        paths.iter().for_each(|p| edit(t, p));
        b.e.reconcile();
        b.until(|b| b.e.ledger().number() == next);
    }
    b.stop()
}
/// The next daemon, until it has nothing to do any more.
fn next(t: &Scratch, seed: Seed, owed: Vec<TestFileRef>, revisions: Vec<Unanswered>) -> Bed {
    let mut b = Bed::start(t, seed);
    b.e.owe(owed);
    b.e.unanswered(revisions).unwrap();
    b.until(|b| b.e.status().ready);
    b.rest();
    b
}
fn all(project: &str) -> Vec<TestFileRef> {
    let tests = (0..TESTS).map(test).chain(["own.test.mjs".into()]);
    tests.map(|t| TestFileRef::new(project, t)).collect()
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_that_was_recorded_and_never_listed_runs_after_the_start() {
    for vitest in [true, false] {
        let t = repo(&format!("unlisted-{vitest}"), vitest);
        let core = vec!["core.mjs".into()];
        let seed = left(&t, &[vec![module(5)], core]);
        // Without the revisions the files are lookup-only misses.
        let b = next(&t, seed, vec![], vec![]);
        assert_eq!(b.tiers, [], "{vitest}");
        let seed = b.stop();
        let revisions = vec![
            revision(2, false, &["m05.mjs"]),
            revision(3, false, &["core.mjs"]),
        ];
        let b = next(&t, seed, vec![], revisions);
        let (edits, _) = b.kinds();
        assert!(edits.contains("core.test.mjs"), "{vitest}: {:?}", b.tiers);
        assert!(edits.contains(&*test(5)), "{vitest}: {:?}", b.tiers);
        assert!(edits.len() < TESTS, "{vitest}: {:?}", b.tiers);
        assert_eq!(b.ran().len(), TESTS + 2, "{vitest}: {:?}", b.tiers);
        b.stop();
    }
}

/// What waited runs, and first of it the test of the file that was edited.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn of_the_files_that_waited_those_of_the_last_edits_go_first() {
    for vitest in [true, false] {
        let t = repo(&format!("waited-{vitest}"), vitest);
        let project = if vitest { "v" } else { "app" };
        let seed = left(&t, &[vec!["core.mjs".into()], vec![module(17)]]);
        let b = next(&t, seed.clone(), all(project), vec![]);
        assert_eq!(b.kinds().0.len(), 0, "{vitest}: {:?}", b.tiers);
        b.stop();
        let b = next(
            &t,
            seed,
            all(project),
            vec![revision(3, true, &["m17.mjs"])],
        );
        // Nothing else has a place in its run: it can be what hung before.
        assert_eq!(b.tiers[0], (Kind::Edit, vec![test(17)]), "{vitest}");
        assert_eq!(b.kinds().0.len(), 1, "{vitest}: {:?}", b.tiers);
        assert_eq!(b.ran().len(), TESTS + 1, "{vitest}: {:?}", b.tiers);
        b.stop();
    }
}

/// A revision that was listed is no reason for a file that did not wait, and
/// none for one that ran since.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_listed_revision_moves_nothing_that_was_not_left_waiting() {
    let t = repo("listed", false);
    let seed = left(&t, &[vec![module(3)], vec![module(4)]]);
    let old = [
        revision(1, true, &["m03.mjs"]),
        revision(2, true, &["m04.mjs"]),
    ];
    // Both ran at revision 1. The change of `m04.mjs` came after it.
    let owed = [3, 4].map(|n| TestFileRef::new("app", test(n)));
    let b = next(&t, seed.clone(), vec![], old.to_vec());
    assert_eq!(b.tiers, []);
    b.stop();
    let b = next(&t, seed, owed.to_vec(), old.to_vec());
    let tier = |n| (b.tiers.iter().find(|t| t.1.contains(&test(n)))).map(|t| t.0);
    assert_eq!(
        [tier(3), tier(4)],
        [Some(Kind::Backlog), Some(Kind::Edit)],
        "{:?}",
        b.tiers
    );
    assert_eq!(b.ran().len(), 2);
    b.stop();
}

/// Each revision is an edit or a checkout by its own size.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_checkout_that_was_recorded_makes_no_edit_and_two_edits_no_checkout() {
    let t = repo("sizes", false);
    let paths: Vec<_> = (0..12).map(module).collect();
    for (name, size, edits) in [("one", 12, 0), ("two", 6, 12)] {
        let sets: Vec<_> = paths.chunks(size).map(<[_]>::to_vec).collect();
        let seed = left(&t, &sets);
        let from = seed.revision - sets.len() as i64 + 1;
        let revisions = sets.iter().zip(from..).map(|(paths, n)| {
            let paths: Vec<_> = paths.iter().map(String::as_str).collect();
            revision(n, false, &paths)
        });
        let b = next(&t, seed, vec![], revisions.collect());
        assert_eq!(b.ran().len(), 12, "{name}: {:?}", b.tiers);
        assert_eq!(b.kinds().0.len(), edits, "{name}: {:?}", b.tiers);
        b.stop();
        t.write("core.mjs", "export default 1;");
    }
}
