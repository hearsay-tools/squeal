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
