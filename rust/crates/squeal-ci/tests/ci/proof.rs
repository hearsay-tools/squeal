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
        let args = s.split_whitespace().map(String::from).collect::<Vec<_>>();
        let actual = run_cli(&args, r);
        let oracle = std::process::Command::new("node")
            .current_dir(r)
            .args([
                "--disable-warning=ExperimentalWarning",
                concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../../plugins/claude-code/dist/cli/squeal.mjs"
                ),
                "ci",
                "proof",
            ])
            .args(&args)
            .output()
            .unwrap();
        assert_eq!(oracle.status.code(), Some(actual.0));
        assert_eq!(String::from_utf8(oracle.stdout).unwrap(), actual.1);
        assert_eq!(String::from_utf8(oracle.stderr).unwrap(), actual.2);
        actual
    };
    let (code, out, _) = run("--against HEAD~ --json --exit-code");
    assert_eq!(code, 0);
    assert_eq!(
        squeal_json::parse(&out).unwrap()["ignoredChangedPaths"][0],
        "other"
    );
    assert_eq!(run("--against HEAD~ --no-config-ignore --exit-code").0, 1);
    let sha = git(r, &["rev-parse", "HEAD~"]).unwrap();
    for carry in [false, true] {
        let b = squeal_json::object! {"format"=>"squeal-results/1","header"=>squeal_json::object!{"commit"=>&sha,"carry"=>carry,"dirty"=>false,"createdAt"=>1,"squealVersion"=>"1","keyFormat"=>21,"source"=>squeal_json::object!{"kind"=>"local"}},"environments"=>squeal_json::array![],"testFiles"=>squeal_json::array![],"observedStartup"=>squeal_json::array![squeal_json::object!{"project"=>"","paths"=>squeal_json::array!["other"]}],"results"=>squeal_json::array![]};
        fs::write(
            r.join("guard.gz"),
            squeal_ci::codec::gzip(squeal_json::to_string(&b).as_bytes()),
        )
        .unwrap();
        let (code, out, _) =
            run("--head=HEAD --against HEAD~ --ignore other --export guard.gz --json --exit-code");
        assert_eq!(code, 1);
        assert!(out.contains(if carry { "refused" } else { "inputs+export" }));
    }
    fs::write(r.join("held"), "y").unwrap();
    save();
    let (code, out, _) = run("--against no-such-commit --against HEAD~ --exit-code");
    assert_eq!(code, 1);
    assert!(out.contains("  held\nno-such-commit: unavailable, not a commit here\n"));
    assert_eq!(run("--ignore a").0, 2);
}

mod evidence;
