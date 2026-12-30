//! 032-1184: the test file the runner did not list is not its readers.
use super::{Repo, fs};

fn assert_unlisted(r: &Repo, file: &str, other: &str) {
    for wait in [&[][..], &["--wait=10000"]] {
        let v = r.status(&[wait, &[file]].concat(), 3);
        let s = &v["selection"];
        assert_eq!(s["reason"], "not-run", "{s}");
        assert_eq!(s["paths"][0]["kind"], "not-run");
        assert_eq!(s["paths"][0]["selects"], 1);
        assert_eq!(s["testFiles"][0]["verdict"], "pass");
        assert_eq!(s["unmatched"].as_array().unwrap().len(), 0);
        let v = r.status(&[wait, &[other]].concat(), 3);
        let s = &v["selection"];
        assert_eq!(s["reason"], "not-run", "{s}");
        assert_eq!(s["paths"][0]["kind"], "not-run");
        assert_eq!(s["paths"][0]["selects"], 0);
        assert_eq!(s["unmatched"][0], other);
    }
    let text = r.run(&["status", file], 3);
    assert!(
        text.contains(&format!("Not run by Squeal: {file}")),
        "{text}"
    );
    for path in [file, other] {
        let text = r.run(&["run", "tests", path, "--wait=10000"], 3);
        assert!(
            text.contains(&format!("Squeal does not run {path}")),
            "{text}"
        );
    }
    // Without a wait, success only acknowledges the request.
    r.run(&["run", "tests", file], 0);
}

#[test]
#[ignore = "requires pnpm install"]
fn vitest_own_include_leaves_out_a_test_but_lists_its_reader() {
    let r = Repo::new();
    fs::create_dir(r.root.join("e2e")).unwrap();
    let file = "e2e/task.test.ts";
    let other = "e2e/other.spec.tsx";
    fs::write(r.root.join(file), "export const value = 1;").unwrap();
    fs::write(r.root.join(other), "").unwrap();
    fs::write(r.root.join("registry.test.mjs"), "import {it,expect} from 'vitest';import {value} from './e2e/task.test.ts';it('reads',()=>expect(value).toBe(1))").unwrap();
    super::readers::readers_with(&r, 0, 0, r#"{"coverage":{"enabled":false}}"#);
    assert_unlisted(&r, file, other);
    fs::write(r.root.join(file), "export const value = 2;").unwrap();
    let v = r.status(&["--wait=20000", file], 1);
    assert_eq!(v["selection"]["paths"][0]["kind"], "not-run");
    assert_eq!(v["selection"]["result"], "fail");
    r.run(&["run", "tests", file, "--wait=10000"], 1);
}

#[test]
fn node_excluded_test_under_project_cwd_vs_ordinary_source() {
    let r = Repo::new();
    fs::write(r.root.join("squeal.config.json"), r#"{"nodeTest":[{"name":"node","cwd":"app","include":["*.check.mjs"],"exclude":["skip*.check.mjs"]}],"coverage":{"enabled":false}}"#).unwrap();
    fs::create_dir(r.root.join("app")).unwrap();
    let file = "app/skip.check.mjs";
    let other = "app/skip2.check.mjs";
    for path in [file, other, "outside.check.mjs"] {
        fs::write(r.root.join(path), "").unwrap();
    }
    fs::write(r.root.join("app/reader.check.mjs"), "import test from 'node:test';import './skip.check.mjs';import '../outside.check.mjs';test('works',()=>{})").unwrap();
    r.run(&["warmup"], 0);
    let v = r.status(&["outside.check.mjs"], 0);
    assert_eq!(v["selection"]["paths"][0]["kind"], "source");
    assert_unlisted(&r, file, other);
    assert!(
        r.run(&["retry", file], 1)
            .contains("not a test file Squeal has keyed")
    );
}

#[test]
fn pytest_uses_its_own_name_glob_not_vitests() {
    let r = Repo::new();
    super::pruned::python::Scratch(r.home.clone()).python();
    fs::write(r.root.join("squeal.config.json"), r#"{"pytest":[{"name":"py","include":["test_*.py"],"exclude":["test_skip*.py"],"python":".venv/bin/python"}],"inputs":{"test_reader.py":["test_skip.py","x.test.mjs"]},"coverage":{"enabled":false}}"#).unwrap();
    fs::write(
        r.root.join("test_reader.py"),
        "def test_works(): assert True\n",
    )
    .unwrap();
    for path in ["test_skip.py", "test_skip_other.py"] {
        fs::write(r.root.join(path), "").unwrap();
    }
    r.run(&["warmup"], 0);
    let v = r.status(&["x.test.mjs"], 0);
    assert_eq!(v["selection"]["paths"][0]["kind"], "source");
    assert_unlisted(&r, "test_skip.py", "test_skip_other.py");
}

#[test]
fn a_test_added_after_the_listing_does_not_select_its_reader() {
    let r = Repo::new();
    fs::write(r.root.join("squeal.config.json"), r#"{"nodeTest":[{"name":"node","include":["*.test.mjs"]}],"inputs":{"x.test.mjs":["new.test.mjs"]},"coverage":{"enabled":false}}"#).unwrap();
    r.run(&["warmup"], 0);
    fs::write(
        r.root.join("x.test.mjs"),
        "import test from 'node:test'; test('edited',()=>{});",
    )
    .unwrap();
    r.status(&["--wait=10000", "x.test.mjs"], 0);
    r.run(&["stop"], 0);
    fs::write(r.root.join("new.test.mjs"), "").unwrap();
    assert!(
        r.run(&["retry", "new.test.mjs"], 3)
            .contains("Not listed yet")
    );
    let v = r.status(&["new.test.mjs"], 3);
    let sel = &v["selection"];
    assert_eq!(sel["paths"][0]["kind"], "pending-discovery", "{sel}");
    assert_eq!(sel["paths"][0]["selects"], 0);
    assert!(sel["testFiles"].as_array().unwrap().is_empty());
}

#[test]
fn a_passing_reader_cannot_cover_for_a_runner_that_failed_to_list() {
    let r = Repo::new();
    fs::write(
        r.root.join("vitest.config.mjs"),
        "throw Error('listing failed')",
    )
    .unwrap();
    fs::write(r.root.join("missing.spec.mjs"), "").unwrap();
    fs::write(
        r.root.join("x.test.mjs"),
        "import './missing.spec.mjs';import test from 'node:test';test('works',()=>{})",
    )
    .unwrap();
    r.run(&["warmup"], 3);
    let v = r.status(&["missing.spec.mjs"], 3);
    assert_eq!(v["selection"]["complete"].as_bool(), Some(false));
    assert_eq!(v["selection"]["testFiles"][0]["verdict"], "pass");
}
