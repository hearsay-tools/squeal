//! The same for a run in a container that stays for the next one. The fixture's
//! docker runs the real wrapper here, so the processes of others are in its sight. It
//! also ends the group of its client, which the daemon of a real one does not:
//! there the child that is not detached stays as well.
use super::*;
use crate::container::{allow, docker};
use crate::lanes::{PASS, Watched, hold, release};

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
/// Two runs at once. What the first one left ends with it, and what the other
/// one started goes on until that ends.
fn ends_beside_another(t: &Scratch, reg: Registration, files: [&str; 2]) {
    let mut w = Watched::new(WorktreeEngine::start(reg, Seed::default(), 0).unwrap());
    let pid = |name: &str| {
        let said = fs::read_to_string(t.0.join(format!("left-{name}"))).unwrap_or_default();
        said.trim().parse::<i32>().ok()
    };
    w.until("both", |_| pid("a").is_some() && pid("b").is_some());
    let (a, b) = (pid("a").unwrap(), pid("b").unwrap());
    assert!(alive(a) && alive(b));
    release(t, "a");
    w.until("the first", |w| w.said(files[0]) == [PASS]);
    let after = (alive(a), alive(b));
    release(t, "b");
    w.settled();
    let end = alive(b);
    for pid in [a, b].into_iter().filter(|&p| alive(p)) {
        let _ = Command::new("/bin/kill").arg(pid.to_string()).status();
    }
    assert_eq!((after, end), ((false, true), false));
    // It asks for its process as its last step.
    assert_eq!(w.said(files[1]), [PASS]);
    w.e.shutdown().unwrap();
}
#[test]
fn a_child_of_pytest_beside_another_run() {
    let t = Scratch::new("left-beside-pytest");
    crate::python::python(&t);
    let project = r#""pytest":[{"name":"py","include":["test_[ab].py"],"python":".venv/bin/python","container":"backend","batchSize":1}]"#;
    t.write("squeal.config.json", &config(project));
    let top = t.0.to_str().unwrap();
    for name in ["a", "b"] {
        t.write(
            &format!("test_{name}.py"),
            &format!(
                "import os, subprocess, time\ndef test_it():\n\
                 \x20   p = subprocess.Popen(['/bin/sleep', '300'], start_new_session=True)\n\
                 \x20   with open('{top}/left-{name}', 'w') as f: f.write(str(p.pid))\n\
                 \x20   while os.path.exists('{top}/hold-{name}'): time.sleep(.01)\n\
                 \x20   assert p.poll() is None\n"
            ),
        );
    }
    hold(&t, &["a", "b"]);
    let reg = docker(&t);
    allow(&t, true);
    ends_beside_another(&t, reg, ["test_a.py", "test_b.py"]);
}
#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn a_child_of_node_test_beside_another_run() {
    let t = Scratch::new("left-beside-node");
    for name in ["a", "b"] {
        t.write(
            &format!("{name}.test.mjs"),
            &format!(
                r#"import test from 'node:test';import fs from 'node:fs';import {{spawn}} from 'node:child_process';
test('it', async () => {{
  const child = spawn('/bin/sleep', ['300'], {{stdio: 'ignore', detached: true}});
  child.unref();
  fs.writeFileSync('../left-{name}', String(child.pid));
  while (fs.existsSync('../hold-{name}')) await new Promise((r) => setTimeout(r, 5));
  process.kill(child.pid, 0);
}});
"#
            ),
        );
    }
    hold(&t, &["a", "b"]);
    let reg = javascript(
        &t,
        r#""nodeTest":[{"name":"app","include":["**/*.test.mjs"],"container":"backend"}]"#,
    );
    ends_beside_another(&t, reg, ["a.test.mjs", "b.test.mjs"]);
}
/// Two warm workers of one host, with a run each.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_child_of_jest_beside_another_run() {
    let t = Scratch::new("left-beside-jest");
    jest_project(&t, "");
    for name in ["a", "b"] {
        t.write(
            &format!("{name}.test.js"),
            &format!(
                r#"const fs = require('node:fs'), {{spawn}} = require('node:child_process');
test('it', async () => {{
  const child = spawn('/bin/sleep', ['300'], {{stdio: 'ignore', detached: true}});
  child.unref();
  fs.writeFileSync('../left-{name}', String(child.pid));
  while (fs.existsSync('../hold-{name}')) await new Promise((r) => setTimeout(r, 5));
  process.kill(child.pid, 0);
}}, 60000);
"#
            ),
        );
    }
    hold(&t, &["a", "b"]);
    let project = JEST.replace("\"config\"", "\"batchSize\":1,\"config\"");
    let reg = javascript(&t, &project);
    ends_beside_another(&t, reg, ["a.test.js", "b.test.js"]);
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
