//! 032-1416. A runner that lists on its machine alone, and the machine refuses.
//! A test there may read a source, so no wait for the source says "pass".
use super::*;

const BOTH: &str = "export const both = 1;";

fn project() -> (Repo, std::ffi::OsString) {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let put = |name: &str, text: &str| fs::write(repo.root.join(name), text).unwrap();
    put(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#,
    );
    put(".gitignore", "node_modules\n");
    put("package.json", r#"{"type":"module"}"#);
    put(
        "vitest.config.mjs",
        "export default {test:{include:['*.spec.mjs']}};",
    );
    put("both.mjs", BOTH);
    put(
        "v.spec.mjs",
        "import {it} from 'vitest'; import './both.mjs'; it('v',()=>{});",
    );
    put(
        "x.test.mjs",
        "import test from 'node:test'; import a from 'node:assert'; import {both} from './both.mjs'; test('x',()=>a.equal(both,1));",
    );
    fs::create_dir_all(repo.root.join("node_modules")).unwrap();
    let vitest = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest");
    std::os::unix::fs::symlink(vitest, repo.root.join("node_modules/vitest")).unwrap();
    commit(&repo, ".");
    let path = configure(&repo.root, &repo.runtime, "remote");
    (repo, path)
}

fn waits(repo: &Repo, path: &std::ffi::OsStr, name: &str) -> (Option<i32>, squeal_json::Value) {
    let mut cli = repo.cli();
    cli.env("PATH", path)
        .args(["status", "--json", "--wait", "25000", name]);
    let out = cli.output().unwrap();
    let v = squeal_json::parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
    (out.status.code(), v["selection"].clone())
}

fn refused(listed: bool) {
    let (repo, path) = project();
    let gone = repo.runtime.join("gone");
    if !listed {
        fs::write(&gone, "").unwrap();
    }
    let daemon = |command: &str| {
        let out = repo.cli().env("PATH", &path).arg(command).output().unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    daemon("start");
    let wait = |name: &str| waits(&repo, &path, name);
    if listed {
        let (code, v) = wait("both.mjs");
        assert_eq!(code, Some(0), "{v:?}");
        assert_eq!(v["testFiles"].as_array().unwrap().len(), 2, "{v:?}");
        // No session with the machine goes on.
        daemon("stop");
        fs::write(&gone, "").unwrap();
        daemon("start");
    }
    fs::write(repo.root.join("both.mjs"), "export const both = 2;").unwrap();
    let (code, v) = wait("v.spec.mjs");
    assert_eq!(code, Some(0), "{v:?}");
    let (code, v) = wait("both.mjs");
    assert_eq!(code, Some(3), "{v:?}");
    assert_eq!(v["reason"], "runner-failed", "{v:?}");
    let run = ["run", "tests", "both.mjs", "--wait", "20000"];
    let out = repo.cli().env("PATH", &path).args(run).output().unwrap();
    assert_eq!(out.status.code(), Some(3), "{out:?}");
}

#[test]
#[ignore = "requires pnpm install"]
fn a_source_has_no_pass_while_the_machine_of_a_runner_was_never_there() {
    refused(false);
}

#[test]
#[ignore = "requires pnpm install"]
fn a_source_has_no_pass_while_the_machine_of_a_listed_runner_is_gone() {
    refused(true);
}
