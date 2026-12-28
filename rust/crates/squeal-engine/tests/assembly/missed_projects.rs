//! 032-1099. A computed import in each project looks for its own copy of
//! the same module. Only one project gets a copy after the first run.
use super::missed_names::put;
use super::missed_there::{module, there};
use super::scratch::{git, project, spec};
use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn each_project_misses_the_module_below_its_own_root() {
    let t = Scratch::new("projects");
    let name = module(&t);
    project(&t, "", &[], &[], "");
    t.write(
        "vitest.config.mjs",
        "export default {test:{projects:['packages/a','packages/b']}}",
    );
    for id in ["a", "b"] {
        let root = format!("packages/{id}");
        put(
            &t,
            &format!("{root}/vitest.config.mjs"),
            &format!(
                "export default {{test:{{name:'{id}',dir:new URL('./src',import.meta.url).pathname}}}}"
            ),
        );
        fs::create_dir(t.0.join("repo").join(&root).join("src")).unwrap();
        spec(
            &t,
            &format!("{root}/src/load.test.mjs"),
            &format!("const p='/{name}';if((await import(p)).default!==1)throw Error('found');"),
        );
    }
    git(&t, &["add", "-A"]);
    let mut e = there(&t);
    let mut seen = vec![];
    while seen.len() < 2 {
        for f in result(&mut e, 0).files {
            assert_eq!(f.decision, Decision::Accepted, "{f:?}");
            assert_eq!(f.remote.as_deref(), Some("fake"));
            assert_eq!(f.states[0].outcome, Outcome::Pass);
            seen.push(f.file.project);
        }
    }
    seen.sort();
    assert_eq!(seen, ["a", "b"]);
    put(&t, &format!("packages/a/{name}"), "export default 2");
    e.reconcile();
    let next = result(&mut e, 0);
    assert_eq!(next.files.len(), 1);
    let f = &next.files[0];
    assert_eq!(f.file.project, "a");
    assert_eq!(f.decision, Decision::Accepted, "{f:?}");
    assert_eq!(f.states[0].outcome, Outcome::Fail, "{f:?}");
    e.shutdown().unwrap();
}
