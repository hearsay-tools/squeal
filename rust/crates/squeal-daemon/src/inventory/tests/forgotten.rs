//! 032-784. Names that a test file no longer has to hold.
use super::*;

fn read(paths: Value, forgotten: Option<Value>) -> Delta {
    let file = object! {"project" => "app", "path" => "a.js"};
    let row = match forgotten {
        None => object! {"testFile" => file, "paths" => paths, "directories" => array![]},
        Some(gone) => object! {
            "testFile" => file, "paths" => paths, "directories" => array!["a.js/1"],
            "forgotten" => object! {"mark" => "a.js/1", "paths" => gone}
        },
    };
    Delta::new(Some(&object! {"observed" => array![row]}), vec![]).unwrap()
}

#[test]
fn they_go_once_with_the_mark_that_ends_the_results_of_before() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    let held = |paths: Value, marked: bool| {
        let row = &load(&tx).unwrap().observed.unwrap()["observed"][0];
        assert_eq!(row["paths"], paths);
        assert_eq!(
            row["directories"].as_array().unwrap().len(),
            usize::from(marked)
        );
    };
    let first = read(array!["x1", "x2", "y"], None);
    assert_eq!(first.merge(&tx).unwrap().after, 1);
    held(array!["x1", "x2", "y"], false);

    // The other file of the project keeps the same name.
    let other = object! {"observed" => array![object! {
        "testFile" => object! {"project" => "app", "path" => "b.js"},
        "paths" => array!["x1"], "directories" => array![]
    }]};
    Delta::new(Some(&other), vec![])
        .unwrap()
        .merge(&tx)
        .unwrap();
    let forget = read(array!["z"], Some(array!["x1", "x2"]));
    assert_eq!(forget.merge(&tx).unwrap().after, 3);
    held(array!["y", "z"], true);
    let rows = load(&tx).unwrap().observed.unwrap();
    assert_eq!(rows["observed"][1]["paths"], array!["x1"]);

    // A run at the new key asks for one of them. The first writer writes again.
    assert_eq!(read(array!["x2"], None).merge(&tx).unwrap().after, 4);
    assert_eq!(forget.merge(&tx).unwrap().after, 4);
    held(array!["x2", "y", "z"], true);
}

/// 032-1220. Three hundred random names, of runs that no worktree here did.
#[test]
fn a_file_loses_its_random_names_once_for_one_mark() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    let id = |n: usize| format!("{n:08x}-6a0c-4d53-9c1e-2f3f5a7d8e90");
    let row = |path: &str, from: usize, count: usize, folder: &str| {
        let made = (from..from + count).map(|n| format!("tmp/{}/x", id(n)));
        let paths: Vec<_> = made.chain(["src/x".to_owned()]).collect();
        let folders = vec![format!("tmp/{}", id(from)), folder.to_owned()];
        object! {
            "testFile" => object! {"project" => "app", "path" => path},
            "paths" => paths, "directories" => folders,
            "recursive" => array![folder],
        }
    };
    let taught = |rows: Value| {
        let report = object! {"observed" => rows};
        let delta = Delta::new(Some(&report), vec![]).unwrap();
        delta.merge(&tx).unwrap();
    };
    // Its folder with all that is below stays: another set names it too.
    let whole = format!("whole/{}", id(0));
    taught(array![
        row("a.js", 0, 300, &whole),
        row("b.js", 0, 200, &whole)
    ]);
    let before = load(&tx).unwrap();
    let forgets = |once: &str| made_up::forgets(load(&tx).unwrap().observed.as_ref(), once);
    assert_eq!(
        forgets("one").unwrap().unwrap().merge(&tx).unwrap().after,
        2
    );
    let after = load(&tx).unwrap().observed.unwrap();
    let a = &after["observed"][0];
    assert_eq!(a["paths"], array!["src/x"]);
    assert_eq!(a["recursive"], array![whole.as_str()]);
    let folders = a["directories"].as_array().unwrap();
    assert_eq!(folders.len(), 2, "{folders:?}");
    let mark = |v: &Value| v.as_str().unwrap().starts_with("a.js/made-up:");
    assert_eq!(folders.iter().filter(|v| mark(v)).count(), 1);
    // A file with few of them keeps all, and its key.
    assert_eq!(
        after["observed"][1],
        before.observed.unwrap()["observed"][1]
    );

    // What the runs of after teach stays, however much and whoever asks.
    taught(array![row("a.js", 1000, 300, &whole)]);
    assert!(forgets("two").unwrap().is_none());
}
