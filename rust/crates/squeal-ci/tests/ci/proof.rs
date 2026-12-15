use squeal_ci::{git_names::git, proof::run_cli};
use std::fs;
#[test]
fn guarded_tree_and_closest_candidate() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    git(r, &["init", "-q"]).unwrap();
    let save = || {
        git(r, &["add", "."]).unwrap();
        git(
            r,
            &[
                "-c",
                "user.email=a@b",
                "-c",
                "user.name=a",
                "commit",
                "-qm",
                "a",
            ],
        )
        .unwrap();
    };
    fs::write(
        r.join("squeal.config.json"),
        r#"{"ci":{"proof":{"ignore":["**"]}},"inputs":["held"]}"#,
    )
    .unwrap();
    save();
    fs::write(r.join("other"), "x").unwrap();
    save();
    let run = |s: &str| {
        run_cli(
            &s.split_whitespace().map(String::from).collect::<Vec<_>>(),
            r,
        )
    };
    let (code, out, _) = run("--against HEAD~ --json --exit-code");
    assert_eq!(code, 0);
    assert_eq!(
        squeal_json::parse(&out).unwrap()["ignoredChangedPaths"][0],
        "other"
    );
    assert_eq!(run("--against HEAD~ --no-config-ignore --exit-code").0, 1);
    fs::write(r.join("held"), "y").unwrap();
    save();
    let (code, out, _) = run("--against no-such-commit --against HEAD~ --exit-code");
    assert_eq!(code, 1);
    assert!(out.contains("  held\nno-such-commit: unavailable, not a commit here\n"));
    assert_eq!(run("--ignore a").0, 2);
}
