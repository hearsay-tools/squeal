//! 032-761. An edited source's own tests are the first to run, also when
//! several tests have its name and none is near it, and whatever else the edit
//! reaches takes nothing away from it: not a failure, not a newer edit.
use super::{
    start_cut::{Bed, TESTS, When, edited, repo, test},
    *,
};
use squeal_engine::outcomes::Transition;
use squeal_scheduler::Kind;
use std::collections::BTreeSet;

const OWN: [&str; 2] = ["y/core.test.mjs", "z/core.test.mjs"];
/// Named before the own tests, so by name and age they come first.
const DIRECT: usize = 6;

fn body(vitest: bool) -> String {
    let from = if vitest { "vitest" } else { "node:test" };
    format!("import {{test}} from '{from}';test('x',()=>{{}});")
}

/// `core.mjs` has no test beside it. Of three with its name two load it.
fn far(name: &str, vitest: bool) -> Scratch {
    let t = repo(name, vitest);
    let body = body(vitest);
    fs::remove_file(t.0.join("repo/core.test.mjs")).unwrap();
    for dir in ["x", "y", "z"] {
        fs::create_dir(t.0.join("repo").join(dir)).unwrap();
    }
    t.write("x/core.test.mjs", &body);
    for own in OWN {
        t.write(own, &format!("import '../core.mjs';{body}"));
    }
    for n in 0..DIRECT {
        t.write(
            &format!("d{n}.test.mjs"),
            &format!("import './core.mjs';{body}"),
        );
    }
    t
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn all_tests_with_the_sources_name_that_load_it_run_first() {
    for vitest in [true, false] {
        for when in [When::Up, When::Listing, When::Down] {
            let label = format!("vitest {vitest}, {when:?}");
            let t = far(&format!("far-{vitest}-{when:?}").to_lowercase(), vitest);
            let (b, _) = edited(&t, when, || t.write("core.mjs", "export default 2;"));
            let mut first: Vec<_> = b.tiers.iter().flat_map(|t| &t.1).take(2).collect();
            first.sort();
            assert_eq!(first, OWN, "{label}: {:?}", b.tiers);
            // Every other one runs once, and what does not load it never.
            let runs: Vec<_> = b.tiers.iter().flat_map(|t| &t.1).collect();
            assert_eq!(runs.len(), b.ran().len(), "{label}: {:?}", b.tiers);
            assert_eq!(runs.len(), TESTS + DIRECT + 3, "{label}: {:?}", b.tiers);
            assert!(!b.ran().contains("x/core.test.mjs"), "{label}");
            b.stop();
        }
    }
}

/// A test with the source's name that loads it only through others is its own
/// too, but it makes the edit's share no larger.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_own_test_that_loads_the_source_through_another_file_has_a_first_place() {
    let t = far("through", false);
    for own in OWN {
        t.write(own, &format!("import '../m00.mjs';{}", body(false)));
    }
    let (b, _) = edited(&t, When::Listing, || {
        t.write("core.mjs", "export default 2;")
    });
    let mut first: Vec<_> = b.tiers.iter().flat_map(|t| &t.1).take(2).collect();
    first.sort();
    assert_eq!(first, OWN, "{:?}", b.tiers);
    // Every test that loads it directly, and one tier of the others.
    let (edits, _) = b.kinds();
    assert_eq!(edits.len(), DIRECT + 1 + 2, "{edits:?}");
    b.stop();
}

/// Whoever is cut off is told all the same, and none is current before its own
/// run has ended (`Bed::due`).
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn what_runs_in_the_background_is_told_and_not_sooner() {
    for when in [When::Up, When::Listing, When::Down] {
        let t = repo(&format!("told-{when:?}").to_lowercase(), true);
        // The longest of all, so no edit has a place for it.
        let last = test(TESTS - 1);
        t.write("m23.mjs", "export {default} from './core.mjs';");
        t.write(
            &last,
            "import v from './m23.mjs';import {test} from 'vitest';
test('x',async()=>{await new Promise(r=>setTimeout(r,400));if(v===3)throw Error('v')});",
        );
        let core = |n: u32| t.write("core.mjs", &format!("export default {n};"));
        let (b, _) = edited(&t, When::Up, || core(2));
        let all: BTreeSet<_> = b.ran().into_iter().map(str::to_owned).collect();
        assert_eq!(all.len(), TESTS + 2);
        let (b, _) = b.edited(&t, when, all, || core(3));
        assert!(b.due.is_empty(), "{when:?}: {:?}", b.due);
        let tier = b.tiers.iter().find(|t| t.1.contains(&last)).unwrap();
        assert_eq!(tier.0, Kind::Backlog, "{when:?}");
        let told: Vec<_> = b.told.iter().filter(|f| f.file.path == last).collect();
        assert_eq!(told.len(), 1, "{when:?}");
        let change = |t: &Transition| (t.from, t.to) == (Some(Outcome::Pass), Outcome::Fail);
        assert!(told[0].transitions.iter().any(change), "{when:?}: {told:?}");
        let s = b.e.status();
        assert!(
            s.files
                .iter()
                .all(|f| f.current || f.file.path == "none.test.mjs")
        );
        b.stop();
    }
}

/// Another source is edited while the background work of the first one runs.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_goes_before_the_rest_of_the_edit_before_it() {
    let t = repo("newer", false);
    t.write("late.mjs", "export default 1;");
    let late = "late.test.mjs";
    t.write(late, &format!("import './late.mjs';{}", body(false)));
    let mut b = Bed::start(&t, Seed::default());
    b.until(|b| b.e.status().ready);
    let seed = b.stop();
    t.write("core.mjs", "export default 2;");
    let mut b = Bed::start(&t, seed);
    let background = |b: &Bed| b.tiers.iter().filter(|t| t.0 == Kind::Backlog).count();
    b.until(|b| background(b) == 2);
    let before = b.tiers.len();
    t.write("late.mjs", "export default 2;");
    b.e.reconcile();
    b.step();
    b.until(|b| b.ran().contains(late));
    // One run may start while the edit is listed, and none is stopped for it.
    let at = b.tiers.iter().position(|t| t.1 == [late]).unwrap();
    assert!(at <= before + 1, "{before}: {:?}", b.tiers);
    assert_eq!(b.tiers[at].0, Kind::Edit);
    b.rest();
    let all: BTreeSet<_> = b.ran();
    assert_eq!(all.len(), TESTS + 3, "{:?}", b.tiers);
    assert!(
        b.e.status()
            .files
            .iter()
            .all(|f| f.current || f.file.path == "none.test.mjs")
    );
    b.stop();
}

/// Nothing names the new file, neither an import nor a read. The folder that
/// the test lists is what the edit changed.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_test_that_lists_a_folder_runs_at_once_when_a_file_comes_into_it() {
    for path in ["data/two.txt", "data/more/two.txt"] {
        let t = repo("lists", true);
        let file = "lists.test.mjs";
        fs::create_dir(t.0.join("repo/data")).unwrap();
        t.write("data/one.txt", "1");
        t.write(
            file,
            "import {test} from 'vitest';import fs from 'node:fs';import './core.mjs';
test('x',()=>{fs.readdirSync('data')});",
        );
        let (b, _) = edited(&t, When::Up, || t.write("core.mjs", "export default 2;"));
        assert!(b.ran().contains(file));
        let due = BTreeSet::from([file.to_owned()]);
        let (b, waited) = b.edited(&t, When::Up, due, || {
            fs::create_dir_all(t.0.join("repo").join(path).parent().unwrap()).unwrap();
            t.write(path, "2");
        });
        assert_eq!(b.tiers, [(Kind::Edit, vec![file.to_owned()])], "{path}");
        assert_eq!(waited, 0, "{path}");
        b.stop();
    }
}

/// It has the source's name and lists the source's folder, but does not load
/// it. So the source has no test of its own, and its direct readers stay.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_test_that_only_lists_the_sources_folder_is_not_its_own() {
    let t = repo("lister", true);
    fs::create_dir(t.0.join("repo/lib")).unwrap();
    fs::create_dir(t.0.join("repo/x")).unwrap();
    let lister = "lib/part.test.mjs";
    t.write(
        lister,
        "import {test} from 'vitest';import fs from 'node:fs';import '../core.mjs';
test('x',()=>{fs.readdirSync('lib')});",
    );
    t.write("lib/part.mjs", "export default 1;");
    let direct: BTreeSet<_> = (0..DIRECT).map(|n| format!("e{n}.test.mjs")).collect();
    for file in &direct {
        t.write(file, &format!("import './lib/part.mjs';{}", body(true)));
    }
    let (b, _) = edited(&t, When::Up, || t.write("core.mjs", "export default 2;"));
    assert!(b.ran().contains(lister));
    let (b, _) = b.edited(&t, When::Up, direct.clone(), || {
        t.write("lib/part.mjs", "export default 2;");
        // With a new path everything is listed again, the lister too.
        t.write("x/new.mjs", "export default 1;");
    });
    let (edits, _) = b.kinds();
    assert_eq!(edits, direct.iter().map(String::as_str).collect());
    assert_eq!(b.ran(), edits);
    b.stop();
}
