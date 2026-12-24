mod exports;
pub(super) mod kit;
mod versions;
mod views;
use kit::*;
use squeal_json::{Value, array, object, parse};
use std::fs;

#[test]
fn full_plan_without_a_worktree_never_has_zero_shards() {
    let tmp = tempfile::tempdir().unwrap();
    let (status, out, err) = run(
        tmp.path(),
        &[
            "--target-seconds=0.5",
            "--max-shards",
            "3",
            "--shard",
            "2/3",
        ],
    );
    assert_eq!(status, 0, "{err}");
    let plan = parse(&out).unwrap();
    assert_eq!(plan["full"], Value::Bool(true));
    assert_eq!(
        plan["reasons"][0].as_str(),
        Some("no-commit: not a git worktree")
    );
    assert_eq!(plan["shards"].as_array().unwrap().len(), 1);
    assert_eq!(plan["shards"][0]["index"], Value::Int(2));
    assert!(err.ends_with("squeal ci select: 0 selected, 0 kept, 3 shard(s)\n"));
}

#[test]
fn first_reason_and_actual_file_pass_at_the_exported_key() {
    let r = Repo::new(&[
        ("a.test.ts", ""),
        ("b.test.ts", ""),
        ("c.test.ts", ""),
        ("d.test.ts", ""),
        ("e.test.ts", ""),
        ("f.test.ts", ""),
        ("g.test.ts", ""),
        ("h.test.ts", ""),
        ("fixtures/skip/a", ""),
        (
            "squeal.config.json",
            r#"{"inputs":{"d.test.ts":["fixtures/**","!fixtures/skip/**"],"e.test.ts":["fixtures/skip/**"]}}"#,
        ),
    ]);
    let mut b = file("b.test.ts", &["x/"]);
    set(
        &mut b,
        "observed",
        object! {"observedModules"=>array!["module.ts"]},
    );
    let mut unit = bundle(
        &r.base,
        vec![
            file("a.test.ts", &["module.ts"]),
            b,
            file("c.test.ts", &["x/"]),
            file("d.test.ts", &[]),
            file("e.test.ts", &[]),
            file("f.test.ts", &[]),
            file("g.test.ts", &[]),
            file("h.test.ts", &[]),
        ],
    );
    let mut results = unit["results"].as_array().unwrap().clone();
    set(&mut results[5], "outcome", "skip");
    let mut case = result("g.test.ts", 0.0);
    set(&mut case, "kind", "test");
    set(&mut case, "fullName", "case");
    set(&mut case, "outcome", "skip");
    results.push(case.clone());
    set(&mut case, "testPath", "h.test.ts");
    set(&mut case, "key", "wrong");
    results.push(case);
    set(&mut unit, "results", results);
    r.export(&unit);
    r.commit(&[
        ("x/deep/new", ""),
        ("module.ts", ""),
        ("i.test.ts", ""),
        ("fixtures/skip/a", "x"),
    ]);
    fs::write(r.root.join("untracked.test.ts"), "not a part of HEAD").unwrap();
    let plan = r.plan(&[]);
    assert_eq!(plan["full"], Value::Bool(false));
    let p = &plan["projects"][0];
    assert_eq!(p["kept"], array!["d.test.ts", "g.test.ts"]);
    let reasons = p["selected"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["reason"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        reasons,
        [
            "closure",
            "observed",
            "listing",
            "declared-input",
            "missing-from-export",
            "missing-from-export",
            "new-file"
        ]
    );
    assert_eq!(p["unknownDurations"], 1);
    assert_eq!(p["selected"][6]["estimatedMs"], 600);
    r.commit(&[("runner.ts", "new")]);
    assert_eq!(
        r.plan(&[])["projects"][0]["selected"][3]["reason"],
        "runner-file"
    );
}

#[test]
fn committed_config_and_pin_control_environment_and_project_scope() {
    let r = Repo::new(&[
        ("a.test.ts", ""),
        (".node-version", "26.13\n"),
        ("squeal.config.json", r#"{"inputs":["x","!y"]}"#),
    ]);
    let mut unit = bundle(&r.base, vec![file("a.test.ts", &[])]);
    set(
        &mut unit,
        "projectDiscovery",
        object! {"vitest"=>array!["packages/*"]},
    );
    r.export(&unit);
    assert_eq!(r.plan(&[])["shards"], array![]);
    assert_eq!(
        r.plan(&["--target-node=v22"])["reasons"],
        array!["environment-mismatch"]
    );
    assert_eq!(
        r.plan(&["--target-platform=darwin"])["reasons"],
        array!["environment-mismatch"]
    );
    assert_eq!(
        r.plan(&["--target-arch=arm64"])["reasons"],
        array!["environment-mismatch"]
    );
    assert_eq!(r.plan(&["--project=other"])["reasons"], array!["no-export"]);
    r.commit(&[(
        "squeal.config.json",
        r#"{"inputs":["!y","x"],"lint":{},"ci":{"proof":{}}}"#,
    )]);
    assert_eq!(
        r.plan(&[])["projects"][0]["selected"][0]["reason"],
        "declared-input"
    );
    r.commit(&[("deep/requirements-ci.txt", "")]);
    assert_eq!(
        r.plan(&[])["reasons"],
        array!["global-trigger: deep/requirements-ci.txt"]
    );
    r.commit(&[("packages/new/item.ts", "")]);
    assert_eq!(
        r.plan(&[])["reasons"][0],
        "new-project: packages/new/item.ts"
    );
    r.commit(&[("squeal.config.json", "{bad")]);
    assert_eq!(
        r.plan(&[])["reasons"][0],
        "global-trigger: squeal.config.json"
    );
}

#[test]
fn only_usable_patterns_can_narrow_the_universe() {
    let r = Repo::new(&[
        ("a.test.ts", ""),
        ("failed.test.ts", ""),
        (".hidden.test.ts", ""),
        ("x/.hidden/b.test.ts", ""),
        ("x/y/c.spec.tsx", ""),
        ("ignored/x.test.ts", ""),
    ]);
    let old = bundle(&r.base, vec![file("a.test.ts", &[])]);
    r.write("../old.gz", &old);
    let mid = r.commit(&[("pnpm-lock.yaml", "")]);
    let mut b = bundle(&mid, vec![file("a.test.ts", &[])]);
    let mut env = environment("unit", "vitest", "**/*.{test,spec}.?(c|m)@(t|j)s?(x)");
    set(
        &mut env,
        "testPatterns",
        object! {"include"=>array!["**/*.test.{ts}"]},
    );
    set(&mut b, "environments", array![env.clone()]);
    r.export(&b);
    assert_eq!(
        r.plan(&["--export=../old.gz"])["reasons"],
        array!["global-trigger: pnpm-lock.yaml", "missing-test-patterns"]
    );
    set(
        &mut env,
        "testPatterns",
        object! {"include"=>array!["**/*.{test,spec}.?(c|m)@(t|j)s?(x)"],"exclude"=>array!["ignored/**"],"dot"=>false},
    );
    set(&mut b, "environments", array![env]);
    r.export(&b);
    assert_eq!(
        r.run(&["--format=list"]).1,
        "failed.test.ts\nx/y/c.spec.tsx\n"
    );
}
