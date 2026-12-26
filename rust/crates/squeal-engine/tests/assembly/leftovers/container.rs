//! The same for a run in a container that stays for the next one. The fixture's
//! docker runs the real wrapper here, so the processes of others are in its sight. It
//! also ends the group of its client, which the daemon of a real one does not:
//! there the child that is not detached stays as well.
use super::*;
use crate::container::{allow, docker};

fn config(runner: &str) -> String {
    format!(
        r#"{{{runner},"containers":{{"backend":{{"image":"demo","keyMode":"image-id"}}}},"coverage":{{"enabled":false}},"baseline":{{"onStart":"lookup-then-run-missing"}}}}"#
    )
}
fn pytest(detached: bool) {
    let t = Scratch::new("left-box-pytest");
    crate::python::python(&t);
    pytest_file(&t, detached);
    let project = r#""pytest":[{"name":"py","include":["test_sample.py"],"python":".venv/bin/python","container":"backend"}]"#;
    t.write("squeal.config.json", &config(project));
    let reg = docker(&t);
    allow(&t, true);
    ends_with_its_run(&t, reg);
}

#[test]
fn a_child_of_pytest() {
    pytest(false);
}
#[test]
fn a_detached_child_of_pytest() {
    pytest(true);
}
/// The runner host stays in the container as well, and Jest's worker with it.
fn javascript(t: &Scratch, project: &str) -> Registration {
    t.write("squeal.config.json", &config(project));
    let native = t.reg();
    let node = native.env.session_node().unwrap();
    let bin = node.parent().unwrap().to_str().unwrap();
    fs::write(t.0.join("js"), format!("{bin}\n")).unwrap();
    let reg = docker(t);
    allow(t, true);
    reg
}
fn node(detached: bool) {
    let t = Scratch::new("left-box-node");
    t.write("a.test.mjs", &js(NODE, detached, ""));
    let reg = javascript(
        &t,
        r#""nodeTest":[{"name":"app","include":["**/*.test.mjs"],"container":"backend"}]"#,
    );
    ends_with_its_run(&t, reg);
}
const JEST: &str = r#""jest":[{"name":"kit","config":"jest.config.js","container":"backend"}]"#;
fn jest(detached: bool) {
    let t = Scratch::new("left-box-jest");
    jest_files(&t, detached);
    let reg = javascript(&t, JEST);
    ends_with_its_run(&t, reg);
}
/// The worker there needs its transformer's service for the next edit too.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_service_of_jests_transformer() {
    let t = Scratch::new("needed-box-jest");
    needed::jest_files(&t, true);
    let reg = javascript(&t, JEST);
    needed::edits_stay_right(&t, reg, "a.test.js");
}

#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn a_child_of_node_test() {
    node(false);
}
#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn a_detached_child_of_node_test() {
    node(true);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_child_of_jest() {
    jest(false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_detached_child_of_jest() {
    jest(true);
}
