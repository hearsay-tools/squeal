use super::*;
use std::{os::unix::fs::symlink, path::Path};

pub(super) fn nodes() -> [PathBuf; 2] {
    static PAIR: std::sync::OnceLock<[PathBuf; 2]> = std::sync::OnceLock::new();
    PAIR.get_or_init(ci_nodes).clone()
}

fn ci_nodes() -> [PathBuf; 2] {
    let mut paths =
        ["SQUEAL_NODE", "SQUEAL_PEER_NODE"].map(|v| PathBuf::from(std::env::var_os(v).unwrap()));
    // Keep the project switch 22 -> 26 -> 22 with either CI host.
    let mut child = Command::new(&paths[0])
        .env_clear()
        .args([
            "-e",
            "process.exit(Number(process.versions.node.split('.')[0]))",
        ])
        .spawn()
        .unwrap();
    until(|| child.try_wait().unwrap().is_some());
    match child.wait().unwrap().code() {
        Some(22) => (),
        Some(26) => paths.swap(0, 1),
        other => panic!("expected Node 22 or 26, got {other:?}"),
    }
    paths
}

fn project(t: &Scratch, command: &str) {
    t.write("squeal.config.json", &format!(r#"{{"nodeTest":[{{"name":"app","node":"{command}","include":["**/*.test.mjs"]}}],"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#));
    t.write(
        "a.test.mjs",
        r#"import test from 'node:test';import n from './n.mjs';import fs from 'node:fs';
test('which',()=>{fs.writeFileSync(process.env.TMPDIR+'/version',process.version);
if(n===2&&!process.version.startsWith('v26'))throw Error('wrong Node')});"#,
    );
}

pub(super) fn point(path: &Path, node: &Path) {
    let next = path.with_extension("next");
    symlink(node, &next).unwrap();
    fs::rename(next, path).unwrap();
}

fn check(e: &mut WorktreeEngine, t: &Scratch, now: u64, version: &str, outcome: Outcome) {
    let host = if t.reg().env.session_node().unwrap() == nodes()[0] {
        "v22.19.0"
    } else {
        "v26.13.0"
    };
    let mut answer = None;
    until(|| {
        e.step(now, 1_000 + now as i64).unwrap();
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        if let Some((id, w)) = e.pending() {
            match w {
                Write::Inventory(index) => {
                    let d = &index.projects["app"].environment.descriptor;
                    assert_eq!(d.runner_version, version);
                    assert_eq!(d.node_version, host);
                }
                Write::Results(r) => answer = Some(r.clone()),
                _ => (),
            }
            e.ack(id).unwrap();
        }
        answer.is_some()
    });
    let r = answer.unwrap();
    assert_eq!(r.files[0].decision, Decision::Accepted);
    assert_eq!(r.files[0].states[0].outcome, outcome);
    assert_eq!(
        fs::read_to_string(t.0.join("tmp/version")).unwrap(),
        version
    );
    assert!(e.status().files[0].current);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn fixed_host_switch_and_restore() {
    let [a, b] = nodes();
    let t = Scratch::new("switch");
    project(&t, "./tool");
    switch_and_restore(&t, t.0.join("repo/tool"), a, b);
}

fn fallback(t: &Scratch) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    project(t, "node");
    t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","env":{"PATH":"early:late"},"include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    let repo = t.0.join("repo");
    for dir in ["early", "late"] {
        fs::create_dir(repo.join(dir)).unwrap();
    }
    t.write("early/node", "#!/definitely/no/such/interpreter\n");
    fs::set_permissions(repo.join("early/node"), fs::Permissions::from_mode(0o755)).unwrap();
    repo.join("late/node")
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn missing_interpreter_fallback_switch_and_restore() {
    let [a, b] = nodes();
    let t = Scratch::new("fallback");
    switch_and_restore(&t, fallback(&t), a, b);
}

fn switch_and_restore(t: &Scratch, tool: PathBuf, a: PathBuf, b: PathBuf) {
    point(&tool, &a);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    check(&mut e, t, 0, "v22.19.0", Outcome::Pass);
    let hosts = e.status().hosts;
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.status().ready
    });
    assert_eq!(e.status().hosts, hosts);
    assert!(e.status().files[0].current);
    point(&tool, &b);
    t.write("n.mjs", "export default 2;");
    e.reconcile();
    check(&mut e, t, 1, "v26.13.0", Outcome::Pass);
    let switched = e.status().files[0].key.clone();
    point(&tool, &a);
    e.reconcile();
    until(|| {
        pump(&mut e, 2);
        e.status().ready
    });
    assert!(!e.status().files[0].current, "{:?}", e.status());
    check(&mut e, t, 2, "v22.19.0", Outcome::Fail);
    let restored = e.status().files[0].key.clone();
    assert_ne!(switched, restored);
    e.shutdown().unwrap();
    let mut fresh = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    check(&mut fresh, t, 0, "v22.19.0", Outcome::Fail);
    assert_eq!(fresh.status().files[0].key, restored);
    fresh.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn path_tracks_project_env_cwd_and_precedence_not_host_path() {
    let [a, b] = nodes();
    let t = Scratch::new("path");
    project(&t, "node");
    t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","cwd":"sub","env":{"PATH":"early::late"},"include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    let repo = t.0.join("repo");
    let sub = repo.join("sub");
    fs::create_dir_all(sub.join("early")).unwrap();
    fs::create_dir(sub.join("late")).unwrap();
    fs::rename(repo.join("a.test.mjs"), sub.join("a.test.mjs")).unwrap();
    t.write("sub/n.mjs", "export default 2;");
    t.write("sub/early/node", "not executable");
    point(&sub.join("late/node"), &a);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    check(&mut e, &t, 0, "v22.19.0", Outcome::Fail);
    let old = e.status();
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 1).is_none());
        e.status().ready
    });
    assert_eq!(e.status().hosts, old.hosts);
    assert!(e.status().files[0].current);
    assert!(e.quiet().unwrap());
    // The empty component names the project cwd. No watcher debounce needed.
    point(&sub.join("node"), &b);
    check(&mut e, &t, 2, "v26.13.0", Outcome::Pass);
    assert_ne!(e.status().files[0].key, old.files[0].key);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn missing_then_replaced_external_target_cannot_reuse_probe() {
    let [a, b] = nodes();
    let t = Scratch::new("missing");
    project(&t, "./tool");
    let target = t.0.join("outside");
    point(&t.0.join("repo/tool"), &target);
    point(&target, &a);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    check(&mut e, &t, 0, "v22.19.0", Outcome::Pass);
    fs::remove_file(&target).unwrap();
    pump(&mut e, 1);
    assert!(!e.status().files[0].current);
    // The stored results are withdrawn before the runner is asked.
    until(|| {
        assert!(pump(&mut e, 1).is_none());
        e.status().problem.is_some()
    });
    assert!(e.status().problem.unwrap().contains("Node executable"));
    point(&target, &b);
    // The error is sticky until the replacement inventory is acknowledged.
    until(|| {
        assert!(pump(&mut e, 1001).is_none());
        e.status().ready
    });
    check(&mut e, &t, 1001, "v26.13.0", Outcome::Pass);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn reverted_during_flight_while_writer_busy() {
    let [a, b] = nodes();
    let t = Scratch::new("flight");
    let target = t.0.join("outside");
    project(&t, "./tool");
    point(&t.0.join("repo/tool"), &target);
    point(&target, &a);
    let mut e = block(&t, Seed::default());
    let key = e.status().files[0].key.clone();
    e.reconcile();
    e.step(1, 1001).unwrap();
    let (token, Write::Revision(_)) = e.pending().unwrap() else {
        panic!()
    };
    point(&target, &b);
    e.step(2, 1002).unwrap();
    point(&target, &a);
    fs::write(t.0.join("tmp/done"), "").unwrap();
    until(|| {
        e.step(2, 1002).unwrap();
        !e.status().executing
    });
    e.ack(token).unwrap();
    let stale = result(&mut e, 2);
    assert_eq!(stale.files[0].decision, Decision::Stale);
    assert!(stale.files[0].states.is_empty());
    assert!(stale.files[0].transitions.is_empty());
    assert_eq!(e.status().files[0].key, key);
    assert_eq!(result(&mut e, 2).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn changed_at_grant_does_not_launch_the_old_selection() {
    let [a, b] = nodes();
    let t = Scratch::new("grant");
    project(&t, "../outside");
    let target = t.0.join("outside");
    point(&target, &a);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.status().ready
    });
    e.step_with(
        1,
        1001,
        |ask| {
            point(&target, &b);
            Some(squeal_scheduler::Grant::local(ask.want))
        },
        |_| {},
    )
    .unwrap();
    assert!(!e.status().ready);
    assert!(!e.status().running);
    check(&mut e, &t, 1, "v26.13.0", Outcome::Pass);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn changed_at_inventory_ack_bars_the_report_even_if_restored_before_next_step() {
    let t = Scratch::new("inventory");
    project(&t, "./tool");
    let target = t.0.join("outside");
    point(&t.0.join("repo/tool"), &target);
    inventory_ack(&t, target);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn fallback_reverted_at_inventory_ack() {
    let t = Scratch::new("fallback-ack");
    inventory_ack(&t, fallback(&t));
}

fn inventory_ack(t: &Scratch, target: PathBuf) {
    let [a, b] = nodes();
    point(&target, &a);
    let mut e = block(t, Seed::default());
    // The run reads only what its walk names. Ask for the listing (032-602).
    e.reconcile();
    fs::write(t.0.join("tmp/done"), "").unwrap();
    until(|| {
        e.step(1, 1001).unwrap();
        let Some((id, w)) = e.pending() else {
            return false;
        };
        let inventory = matches!(w, Write::Inventory(_));
        if inventory {
            point(&target, &b);
        }
        e.ack(id).unwrap();
        inventory
    });
    assert!(!e.status().ready);
    point(&target, &a);
    let stale = result(&mut e, 1);
    assert_eq!(stale.files[0].decision, Decision::Stale);
    assert!(stale.files[0].states.is_empty());
    assert_eq!(result(&mut e, 1).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn missing_at_results_ack_publishes_history_not_current() {
    let [a, b] = nodes();
    let t = Scratch::new("results");
    project(&t, "../outside");
    let target = t.0.join("outside");
    point(&target, &a);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        e.step(0, 1000).unwrap();
        let Some((id, w)) = e.pending() else {
            return false;
        };
        if let Write::Results(r) = w {
            assert_eq!(r.files[0].decision, Decision::Accepted);
            fs::remove_file(&target).unwrap();
            e.ack(id).unwrap();
            return true;
        }
        e.ack(id).unwrap();
        false
    });
    assert!(e.pending().is_none());
    assert!(e.status().files[0].known.is_some());
    assert!(!e.status().files[0].current);
    point(&target, &b);
    check(&mut e, &t, 1, "v26.13.0", Outcome::Pass);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn interpreter_appears_before_fallback() {
    let [a, b] = nodes();
    let t = Scratch::new("shebang");
    point(&fallback(&t), &a);
    let shell = t.0.join("shell");
    t.write(
        "early/node",
        &format!("#!{}\nexec '{}' \"$@\"\n", shell.display(), b.display()),
    );
    t.write("n.mjs", "export default 2;");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    check(&mut e, &t, 0, "v22.19.0", Outcome::Fail);
    point(&shell, Path::new("/bin/sh"));
    check(&mut e, &t, 1, "v26.13.0", Outcome::Pass);
    fs::remove_file(shell).unwrap();
    check(&mut e, &t, 2, "v22.19.0", Outcome::Fail);
    e.shutdown().unwrap();
}
