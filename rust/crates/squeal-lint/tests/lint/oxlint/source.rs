use super::*;

#[test]
fn oxlint_rechecks_after_the_child_and_before_the_next_invocation() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    let target = dir.path().join("other.ts");
    fs::write(&target, "a").unwrap();
    let untouched = std::time::UNIX_EPOCH;
    fs::File::open(&target)
        .unwrap()
        .set_times(fs::FileTimes::new().set_accessed(untouched))
        .unwrap();
    let mut ox = OxlintProvider::new(mock(
        &root,
        r#"
        echo invoked >> calls
        ln -sf ../other.ts a.ts
        echo '{"number_of_files":1,"diagnostics":[]}'
    "#,
    ));
    ox.open(ObjectFormat::Sha1).unwrap();
    for _ in 0..2 {
        let report = ox.lint(&[file("a.ts", "a")]).unwrap();
        assert!(matches!(
            report.results["a.ts"],
            LintFileResult::Unknown { .. }
        ));
    }
    assert_eq!(fs::read_to_string(root.join("calls")).unwrap(), "invoked\n");
    assert_eq!(target.metadata().unwrap().accessed().unwrap(), untouched);
}
