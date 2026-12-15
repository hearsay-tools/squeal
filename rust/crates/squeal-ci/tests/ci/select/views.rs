use super::*;
use squeal_ci::select::read_manifest;

#[test]
fn fixed_and_dynamic_shards_use_newest_estimates_and_break_load_ties_by_index() {
    let r = Repo::new(&[
        ("a.test.ts", ""),
        ("b.test.ts", ""),
        ("c.test.ts", ""),
        ("d.test.ts", ""),
    ]);
    let mut b = bundle(&r.base, vec![]);
    r.export(&b);
    let mut h = header(&r.base);
    set(&mut h, "createdAt", 200_i64);
    set(&mut b, "header", h);
    set(
        &mut b,
        "results",
        array![
            result("a.test.ts", 300.25),
            result("b.test.ts", 100.0),
            result("c.test.ts", 200.0)
        ],
    );
    r.write("../new.gz", &b);
    let p = r.plan(&["--export=../new.gz", "--target-seconds=0.5"]);
    let shards = &p["shards"];
    assert_eq!(shards[0]["count"], 2);
    assert_eq!(shards[0]["files"][0]["path"], "a.test.ts");
    assert_eq!(shards[0]["files"][1]["path"], "c.test.ts");
    assert_eq!(shards[0]["estimatedMs"], Value::Real(500.25));
    assert_eq!(p["projects"][0]["unknownDurations"], 1);
    let (code, list, err) = r.run(&["--format=list", "--shard=2/2", "-z"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(list, "b.test.ts\0d.test.ts\0");
    let partial = r.run(&["--shard=2/3"]).1;
    assert!(
        read_manifest(&partial)
            .unwrap_err()
            .ends_with("shard 1 of 1 names itself 2/3")
    );
    let full = r.run(&[]).1;
    assert!(read_manifest(&full.replace("a.test.ts", "..\\\\escape.ts")).is_err());
    assert!(read_manifest(&full.replace("missing-from-export", "future-reason")).is_ok());
    // JS Number.isSafeInteger accepts integral doubles, never fractions.
    assert!(read_manifest(&full.replace(r#""index": 1"#, r#""index": 1.0"#)).is_ok());
    assert!(read_manifest(&full.replace(r#""count": 1"#, r#""count": 1.1"#)).is_err());
    assert!(
        read_manifest("{bad")
            .unwrap_err()
            .starts_with("the manifest is not JSON")
    );
}

#[test]
fn runner_views_escape_or_refuse_literals_and_restrict_multi_runner_sharding() {
    let r = Repo::new(&[("pkg/a[1].test.ts", ""), ("pkg/b.test.ts", "")]);
    let mut b = bundle(&r.base, vec![file("pkg/b.test.ts", &[])]);
    let mut node = environment("unit", "node-test", "*");
    set(
        &mut node,
        "testPatterns",
        object! {"cwd"=>"./pkg/","include"=>array!["*.test.ts"]},
    );
    set(
        &mut b,
        "environments",
        array![
            node,
            environment("jest", "jest", "**/*.test.ts"),
            environment("py", "pytest", "**/*.test.ts")
        ],
    );
    r.export(&b);
    assert_eq!(r.run(&["--shards=1"]).0, 2);
    assert_eq!(
        r.run(&["--format=args", "--runner=node-test", "-z"]).1,
        "a[[]1[]].test.ts\0"
    );
    assert_eq!(
        r.run(&["--format=list", "--relative-to-cwd", "--project=unit"])
            .1,
        "a[1].test.ts\n"
    );
    assert_eq!(
        r.run(&["--format=args", "--runner=jest"]).1,
        "--runTestsByPath\npkg/a[1].test.ts\npkg/b.test.ts\n"
    );
    assert_eq!(r.run(&["--format=args", "--runner=pytest"]).0, 2);
    r.commit(&[("pkg/{a,b}.test.ts", "")]);
    let p = r.plan(&["--project=unit"]);
    assert_eq!(p["reasons"], array!["unsafe-path: pkg/{a,b}.test.ts"]);
    assert_eq!(p["projects"][0]["selected"][1]["reason"], "unsafe-path");
}

#[test]
fn usage_errors_precede_git_reads() {
    let dir = tempfile::tempdir().unwrap();
    for args in [
        vec!["--unknown"],
        vec!["--base", "--out"],
        vec!["--to=x", "--to=y"],
        vec!["-z"],
        vec!["--relative-to-cwd"],
        vec!["--format=args", "--runner=vitest"],
        vec!["--shards=0"],
        vec!["--shards=1", "--shard=1/2"],
        vec!["--target-seconds=1e2"],
        vec!["--max-shards=2"],
    ] {
        let (code, out, err) = run(dir.path(), &args);
        assert_eq!(code, 2, "{args:?}");
        assert!(out.is_empty());
        assert!(err.contains("\nusage: squeal ci select "));
    }
}

#[test]
fn github_appends_only_totals_for_the_whole_plan() {
    // Pass GITHUB_OUTPUT to a child test process, never change the suite's environment.
    if let Some(root) = std::env::var_os("SQUEAL_SELECT_TEST_ROOT") {
        let (code, out, err) = run(
            std::path::Path::new(&root),
            &[
                "--base=HEAD",
                "--export=../export.gz",
                "--shard=2/3",
                "--out=plan/sub/manifest",
                "--github-output",
            ],
        );
        assert_eq!(code, 0, "{err}");
        assert!(out.is_empty());
        return;
    }
    let r = Repo::new(&[("a.test.ts", "")]);
    r.export(&bundle(&r.base, vec![]));
    let github = r.root.join("output");
    fs::write(&github, "previous=1\n").unwrap();
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "ci::select::views::github_appends_only_totals_for_the_whole_plan",
        ])
        .env("SQUEAL_SELECT_TEST_ROOT", &r.root)
        .env("GITHUB_OUTPUT", &github)
        .env_remove("SQUEAL_SELECT_ORACLE")
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{}",
        String::from_utf8_lossy(&child.stdout)
    );
    let data = fs::read_to_string(github).unwrap();
    assert_eq!(
        data,
        format!(
            "previous=1\nfull=false\nselected_count=1\nshard_count=3\nmatrix={{\"shard\":[1,2,3]}}\nexport_commits={}\n",
            r.base
        )
    );
    let manifest = fs::read_to_string(r.root.join("plan/sub/manifest")).unwrap();
    assert_eq!(parse(&manifest).unwrap()["shards"][0]["index"], 2);
}
