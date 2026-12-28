// Review-only seam probe. Stored walks must have imports: Part::keep rejects
// None. A complete cache can answer affected itself; a partial one cannot.
#[test]
fn review_conservative_affected_ends_201_walks_after_a_small_count() {
    let mut part = Part::default();
    let mut conservative = Affected::default();
    for n in 0..201 {
        let file = TestFileRef { project: "p".into(), path: format!("t{n}.test.mjs") };
        let walk = Closure {
            test_file: file.clone(),
            paths: vec![Arc::from(file.path.as_str())],
            packages: None,
            imports: Some(vec![]),
            globs: None,
        };
        part.files.push(file.clone());
        part.keep(walk);
        conservative.transitive.push(file);
    }
    let changes = [InvalidatedPath { path: "data.json".into(), kind: Change::Change }];
    assert!(part.is_walked());
    let known = part.reached(&changes).unwrap();
    assert!(known.direct.is_empty() && known.transitive.is_empty());
    assert_eq!(part.closures.len(), 201);
    println!("complete cache: pre-count 0; actual walks ended 0");
    // One missing walk makes the runner's affected answer necessary. Its
    // conservative answer may legally over-select tests without losing one.
    let missing = part.files[0].clone();
    part.forget(&[missing]);
    assert!(!part.is_walked());
    let predicted = part.files.len() - part.holds(&changes);
    assert_eq!(predicted, 1);
    assert!(part.reached(&changes).is_none());
    part.invalidate(&changes, &conservative);
    let needed = part.files.len() - part.closures.len();
    assert_eq!(needed, 201);
    println!("partial cache, conservative adapter: pre-count {predicted}; actual walks needed {needed}");
}
