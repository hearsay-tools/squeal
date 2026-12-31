//! 032-1276. Beside a remote the reason of a failed runner named the call that
//! failed. The live host fails at one call and the retry in a new host at
//! another, so a session heard of one broken config twice.
use super::*;

const SETTINGS: &str = r#"{"nodeTest":[{"name":"app","include":["*.fixture.mjs"]}],"coverage":{"enabled":false},"complexity":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#;
const GOOD: &str = "export default {test:{cache:false,include:['*.spec.mjs']}};";
const BROKEN: &str = "config is broken";
const FILES: [&str; 5] = ["status", "--wait", "20000", "v.spec.mjs", "n.fixture.mjs"];

#[test]
fn a_config_that_breaks_beside_a_remote_is_told_once() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let put = |name: &str, text: &str| fs::write(repo.root.join(name), text).unwrap();
    put("squeal.config.json", SETTINGS);
    put("vitest.config.mjs", GOOD);
    put("v.spec.mjs", "import {it} from 'vitest';it('v',()=>{});");
    put(
        "n.fixture.mjs",
        "import test from 'node:test';test('n',()=>{});",
    );
    let modules = repo.root.join("node_modules");
    fs::create_dir_all(&modules).unwrap();
    for name in ["vitest", "@vitest"] {
        let real = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/");
        let real = fs::canonicalize(format!("{real}{name}")).unwrap();
        std::os::unix::fs::symlink(real, modules.join(name)).unwrap();
    }
    let path = configure(&repo.root, &repo.runtime, "local");
    let path = path.to_str().unwrap();
    let hook = |name: &str, event: &str| {
        let out = repo.hook_output("claude-code", "one", name, event, &[("PATH", path)]);
        String::from_utf8(out.stdout).unwrap()
    };
    let current = || {
        let out = repo.cli().env("PATH", path).args(FILES).output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{out:?}");
    };
    let tools = |count: usize| {
        let mut said = String::new();
        for _ in 0..count {
            said += &hook("post-tool-batch", "PostToolBatch");
            std::thread::sleep(Duration::from_millis(400));
        }
        said
    };
    hook("session-start", "SessionStart");
    current();
    tools(3);
    for n in 0..3 {
        put(
            "vitest.config.mjs",
            &format!("throw Error('{BROKEN}');{GOOD}//{n}"),
        );
        let said = tools(10);
        assert_eq!(said.matches(BROKEN).count(), 1, "{n}: {said}");
        let line = format!("the vitest runner could not list its test files: {BROKEN}. ");
        assert!(said.contains(&line), "{said}");
        put("vitest.config.mjs", GOOD);
        current();
        let said = tools(2);
        assert!(!said.contains("could not list"), "{said}");
    }
}
