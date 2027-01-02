//! 032-590: results saved under an earlier adapter version are dropped once,
//! in CI as in a local store. These call the Rust commands directly: the
//! TypeScript selector keeps such files, so the oracle would differ.
use super::*;
use squeal_ci::{codec::read_bundle, export, select::run_cli, versions::*};

/// Two projects of one export, `unit` (a, b) and `node` (c), each under a version.
fn two(r: &Repo, vitest: &str, node: &str) -> Value {
    let mut b = bundle(
        &r.base,
        vec![
            file("a.test.ts", &[]),
            file("b.test.ts", &[]),
            file("c.check.ts", &[]),
        ],
    );
    let mut envs = vec![];
    for (name, runner, include, version) in [
        ("unit", "vitest", "**/*.test.ts", vitest),
        ("node", "node-test", "**/*.check.ts", node),
    ] {
        let mut env = environment(name, runner, include);
        let mut descriptor = env["descriptor"].clone();
        set(&mut descriptor, "adapterVersion", version);
        set(&mut env, "descriptor", descriptor);
        envs.push(env);
    }
    set(&mut b, "environments", envs);
    for list in ["testFiles", "results"] {
        let mut rows = b[list].as_array().unwrap().clone();
        set(&mut rows[2], "project", "node");
        set(&mut b, list, rows);
    }
    b
}
fn repo() -> Repo {
    Repo::new(&[("a.test.ts", ""), ("b.test.ts", ""), ("c.check.ts", "")])
}
fn select(r: &Repo, args: &[&str]) -> (Value, String) {
    let argv = [&["--base=HEAD", "--to=HEAD", "--export=../export.gz"], args].concat();
    let argv = argv.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let (code, out, err) = run_cli(&argv, &r.root);
    assert_eq!(code, 0, "{err}");
    (parse(&out).unwrap(), err)
}
/// `(full, reasons, kept, selected)` of project `name`.
fn project(plan: &Value, name: &str) -> (bool, Value, Value, usize) {
    let p = plan["projects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["project"] == name)
        .unwrap();
    (
        p["full"].as_bool().unwrap(),
        p["reasons"].clone(),
        p["kept"].clone(),
        p["selected"].as_array().unwrap().len(),
    )
}

#[test]
fn an_export_under_an_earlier_adapter_version_runs_its_project_in_full() {
    let r = repo();
    let mismatch = || array!["environment-mismatch"];
    let unit = || array!["a.test.ts", "b.test.ts"];
    let node = || array!["c.check.ts"];
    for vitest in [VITEST, OBSERVED_VITEST] {
        r.export(&two(&r, vitest, NODE_TEST));
        let (plan, err) = select(&r, &[]);
        assert_eq!(project(&plan, "unit"), (false, array![], unit(), 0));
        assert_eq!(project(&plan, "node"), (false, array![], node(), 0));
        assert!(!err.contains("adapter version"), "{err}");
    }
    for vitest in [
        "3",
        "3+observe.7",
        "4+observe.7",
        "4+observe.8",
        "4+observe.9",
        "4",
        "4+observe.10",
    ] {
        r.export(&two(&r, vitest, NODE_TEST));
        let (plan, err) = select(&r, &[]);
        assert_eq!(project(&plan, "unit"), (true, mismatch(), array![], 2));
        assert_eq!(project(&plan, "node"), (false, array![], node(), 0));
        assert!(
            err.contains(&format!(
                "../export.gz: project \"unit\" was saved under vitest adapter version {vitest}, which this Squeal does not use; its results prove nothing\n"
            )),
            "{err}"
        );
    }
    r.export(&two(&r, VITEST, "14"));
    let (plan, _) = select(&r, &[]);
    assert_eq!(project(&plan, "unit"), (false, array![], unit(), 0));
    assert_eq!(project(&plan, "node"), (true, mismatch(), array![], 1));
}

#[test]
fn a_current_export_beside_an_earlier_one_still_keeps_its_files() {
    let r = repo();
    r.export(&two(&r, "3", "12"));
    r.write("../new.gz", &two(&r, VITEST, NODE_TEST));
    let (plan, _) = select(&r, &["--export=../new.gz"]);
    assert_eq!(plan["full"], Value::Bool(false));
    assert_eq!(project(&plan, "unit").3, 0);
    assert_eq!(project(&plan, "node").3, 0);
}

fn produced(mut bundle: Value, version: &str) -> Value {
    let mut header = bundle["header"].clone();
    set(&mut header, "squealVersion", version);
    set(&mut bundle, "header", header);
    bundle
}

#[test]
fn a_beta_that_omitted_glob_listings_cannot_keep_vitest_passes() {
    let r = repo();
    for version in ["0.2.0-beta.9", "0.2.0-beta.255"] {
        let old = produced(two(&r, OBSERVED_VITEST, NODE_TEST), version);
        r.export(&old);
        let (plan, err) = select(&r, &[]);
        assert_eq!(project(&plan, "unit").3, 2, "{plan}");
        assert_eq!(project(&plan, "node").2, array!["c.check.ts"]);
        assert!(err.contains("import.meta.glob"), "{err}");
    }
    let new = produced(two(&r, OBSERVED_VITEST, NODE_TEST), "0.2.0-beta.256");
    r.write("../new.gz", &new);
    let (plan, _) = select(&r, &["--export=../new.gz"]);
    assert_eq!(project(&plan, "unit").3, 0, "{plan}");
}

#[test]
fn carry_leaves_out_only_the_projects_with_incompatible_results() {
    let r = repo();
    // The plan of an earlier Squeal, which kept every file.
    fs::write(r.root.join("../plan.json"), r#"{"format":"squeal-select/1","to":{"commit":null},"exports":[],"full":false,"reasons":[],"shards":[],"projects":[
      {"project":"unit","runner":"vitest","full":false,"reasons":[],"selected":[],"kept":["a.test.ts","b.test.ts"],"keptCount":2,"unknownDurations":0},
      {"project":"node","runner":"node-test","full":false,"reasons":[],"selected":[],"kept":["c.check.ts"],"keptCount":1,"unknownDurations":0}]}"#).unwrap();
    let carried = |bundle: Value| {
        r.export(&bundle);
        let argv = [
            "--select=../plan.json",
            "--carry=../export.gz",
            "--out=../out.gz",
        ];
        let (code, _, err) = export::run_cli(&argv.map(String::from), &r.root);
        assert_eq!(code, 0, "{err}");
        let out = read_bundle(&fs::read(r.root.join("../out.gz")).unwrap()).unwrap();
        let of = |list: &str, key: &str| {
            out[list]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| f[key].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        (of("testFiles", "path"), of("environments", "project"), err)
    };
    let (files, envs, err) = carried(two(&r, OBSERVED_VITEST, NODE_TEST));
    assert_eq!(files, ["c.check.ts", "a.test.ts", "b.test.ts"], "{err}");
    assert_eq!(envs, ["node", "unit"]);
    let (files, envs, err) = carried(two(&r, "3+observe.7", NODE_TEST));
    assert_eq!(files, ["c.check.ts"], "{err}");
    assert_eq!(envs, ["node"]);
    assert!(
        err.contains("not carried: 2 test files keyed in another environment"),
        "{err}"
    );
    let (files, envs, _) = carried(two(&r, VITEST, "12"));
    assert_eq!(files, ["a.test.ts", "b.test.ts"]);
    assert_eq!(envs, ["unit"]);
    let old = produced(two(&r, VITEST, NODE_TEST), "0.2.0-beta.255");
    let (files, envs, err) = carried(old);
    assert_eq!(files, ["c.check.ts"], "{err}");
    assert_eq!(envs, ["node"]);
    assert!(err.contains("import.meta.glob"), "{err}");
}
