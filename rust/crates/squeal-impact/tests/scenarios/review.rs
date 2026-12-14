use super::*;

#[test]
fn symlinked_cwd_resolves_names_and_cuts_but_not_outside_paths() {
    let r = Repo::new();
    r.test("t", 1000, &["a.ts"]);
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(r.root.path(), &link).unwrap();
    let read = |args: &[&str]| {
        report(
            &link,
            &Options::parse(args.iter().copied()).unwrap(),
            "squeal",
        )
    };
    let args = ["a.ts", "--cut=a.ts:missing.ts"];
    let answer = read(&args).unwrap();
    assert_eq!(answer["v"], 3);
    assert_eq!(answer, r.read(&args));
    assert_eq!(
        read(&["../other"]).unwrap()["available"],
        Value::Bool(false)
    );
    assert!(
        read(&["--cut=../other"])
            .unwrap_err()
            .contains("outside the worktree")
    );
}
