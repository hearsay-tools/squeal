// Review-only probe: a legal conservative affected answer may invalidate more
// walks than the path-only pre-count predicts. This changes ordering, not keys.
#[test]
fn review_conservative_affected_ends_201_walks_after_a_small_count() {
    let mut part = Part::default();
    let mut affected = Affected::default();
    for n in 0..201 {
        let file = TestFileRef { project: "p".into(), path: format!("t{n}.test.mjs") };
        let walk = Closure {
            test_file: file.clone(),
            paths: vec![Arc::from(file.path.as_str())],
            packages: None,
            imports: None,
            globs: None,
        };
        part.files.push(file.clone());
        part.closures.insert(file.clone(), walk);
        affected.transitive.push(file);
    }
    let changes = [InvalidatedPath { path: "data.json".into(), kind: Change::Change }];
    let predicted = part.files.len() - part.holds(&changes);
    assert_eq!(predicted, 0);
    part.invalidate(&changes, &affected);
    let ended = part.files.len() - part.closures.len();
    assert_eq!(ended, 201);
    println!("conservative adapter: pre-count {predicted}; actual walks ended {ended}");
}
