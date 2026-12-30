//! 003-52: one failed runner costs only its own files.
use super::*;

const BOTH: &str = r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#;

/// A Vite config that names Vitest, beside a healthy node:test project.
pub(super) fn mixed(name: &str) -> Scratch {
    let t = Scratch::new(name);
    t.write("squeal.config.json", BOTH);
    t.write(".gitignore", "node_modules/\n");
    t.write("package.json", r#"{"type":"module"}"#);
    t.write(
        "vite.config.mjs",
        "// vitest\nexport default {test:{include:['*.spec.mjs']}};",
    );
    t.write("v.spec.mjs", "import {it} from 'vitest'; it('v',()=>{});");
    uninstall(&t);
    t
}
fn vitest(t: &Scratch) -> PathBuf {
    let modules = t.0.join("repo/node_modules");
    fs::create_dir_all(&modules).unwrap();
    modules.join("vitest")
}
pub(super) fn install(t: &Scratch) {
    let at = vitest(t);
    fs::remove_dir_all(&at).unwrap();
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
        at,
    )
    .unwrap();
}
/// An install that cannot load. Without it the scratch, which is inside this
/// repository, would find the repository's own Vitest.
fn uninstall(t: &Scratch) {
    let at = vitest(t);
    if at.is_symlink() {
        fs::remove_file(&at).unwrap();
    }
    fs::create_dir(&at).unwrap();
    fs::write(
        at.join("package.json"),
        r#"{"name":"vitest","version":"0.0.0","exports":{}}"#,
    )
    .unwrap();
}
pub(super) fn clock(start: Instant) -> u64 {
    start.elapsed().as_millis() as u64
}
/// The retry clock is the engine's, so these tests let it move.
fn drive(e: &mut WorktreeEngine, at: Instant, mut done: impl FnMut(&WorktreeEngine) -> bool) {
    until(|| {
        pump(e, clock(at));
        done(e)
    });
}
fn paths(e: &WorktreeEngine) -> Vec<(String, bool)> {
    e.status()
        .files
        .into_iter()
        .map(|f| (f.file.path, f.current))
        .collect()
}
fn settled(e: &WorktreeEngine) -> bool {
    let c = e.control();
    c.ready && !c.running && !c.retrying && e.status().files.iter().all(|f| f.current)
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_healthy_runner_lists_and_runs_beside_a_failed_one() {
    let t = mixed("beside");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let at = Instant::now();
    drive(&mut e, at, settled);
    assert_eq!(paths(&e), [("a.test.mjs".into(), true)]);
    let failed = e.failed_runners();
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].runner, "vitest");
    assert_eq!(failed[0].project, None);
    assert!(failed[0].reason.contains("vitest"), "{failed:?}");
    assert!(!failed[0].reason.contains('\n'));
    assert_eq!(e.control().failed_runners, 1);
    assert!(e.control().problem.is_none());
    // No loss of the healthy session, and only its pid is a live host.
    assert!(e.status().last_loss.is_none(), "{:?}", e.status());
    assert_eq!(e.status().hosts.len(), 1);
    // An edit is answered without waiting for the failed runner.
    let host = e.status().hosts[0];
    t.write("n.mjs", "export default 2;");
    e.reconcile();
    drive(&mut e, at, |e| e.control().revision == 1 && settled(e));
    assert_eq!(e.status().hosts, [host]);
    assert_eq!(e.failed_runners().len(), 1);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_installed_runner_comes_back_without_a_restart() {
    let t = mixed("back");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let at = Instant::now();
    drive(&mut e, at, settled);
    install(&t);
    // Ignored by git: only the retry can find it.
    e.retry_failed();
    assert!(e.control().retrying);
    drive(&mut e, at, |e| settled(e) && e.failed_runners().is_empty());
    assert_eq!(e.status().files.len(), 2, "{:?}", e.status());
    assert!(!e.withheld().covers("anything"));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_runner_that_fails_later_keeps_the_history_of_its_files() {
    let t = mixed("later");
    install(&t);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let at = Instant::now();
    drive(&mut e, at, settled);
    let spec = e
        .status()
        .files
        .into_iter()
        .find(|f| f.file.path == "v.spec.mjs")
        .unwrap();
    let run = spec.known.unwrap().run.run_id;
    t.write("vite.config.mjs", "throw new Error('no vitest today');");
    e.reconcile();
    drive(&mut e, at, |e| settled(e) && e.failed_runners().len() == 1);
    assert_eq!(paths(&e), [("a.test.mjs".into(), true)]);
    assert!(e.withheld().covers(&spec.file.project));
    assert!(!e.withheld().covers("app"));
    t.write(
        "vite.config.mjs",
        "// vitest\nexport default {test:{include:['*.spec.mjs']}};",
    );
    e.reconcile();
    drive(&mut e, at, |e| settled(e) && e.failed_runners().is_empty());
    let back = e
        .status()
        .files
        .into_iter()
        .find(|f| f.file.path == "v.spec.mjs")
        .unwrap();
    // The same key again: its result still counts, and it did not run twice.
    assert_eq!(back.known.unwrap().run.run_id, run);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_project_without_its_node_is_a_failed_runner() {
    let t = Scratch::new("no-node");
    t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]},{"name":"other","include":["*.spec.mjs"],"node":"./tool"}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    t.write(
        "b.spec.mjs",
        "import test from 'node:test';test('b',()=>{});",
    );
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let at = Instant::now();
    drive(&mut e, at, settled);
    assert_eq!(paths(&e), [("a.test.mjs".into(), true)]);
    let failed = e.failed_runners();
    assert_eq!(failed[0].project.as_deref(), Some("other"));
    assert!(failed[0].reason.contains("Node executable"), "{failed:?}");
    let node = std::env::var_os("SQUEAL_NODE").unwrap();
    std::os::unix::fs::symlink(node, t.0.join("repo/tool")).unwrap();
    drive(&mut e, at, |e| settled(e) && e.failed_runners().is_empty());
    assert_eq!(e.status().files.len(), 2);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn two_failed_runners_are_both_named() {
    let t = mixed("two");
    t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]},{"name":"other","include":["*.x.mjs"],"node":"./tool"}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let at = Instant::now();
    drive(&mut e, at, settled);
    assert_eq!(paths(&e), [("a.test.mjs".into(), true)]);
    let names: Vec<_> = e
        .failed_runners()
        .into_iter()
        .map(|f| (f.runner, f.project))
        .collect();
    assert_eq!(
        names,
        [
            ("vitest".into(), None),
            ("node-test".into(), Some("other".into()))
        ]
    );
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_lone_failed_runner_rejects_and_is_named() {
    let t = mixed("alone");
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let at = Instant::now();
    drive(&mut e, at, |e| e.control().problem.is_some());
    assert!(!e.control().ready);
    assert_eq!(e.failed_runners()[0].runner, "vitest");
    install(&t);
    drive(&mut e, at, settled);
    assert!(e.failed_runners().is_empty());
    assert_eq!(paths(&e), [("v.spec.mjs".into(), true)]);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_quiet_worktree_stops_its_retry() {
    let t = mixed("quiet");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let at = Instant::now();
    drive(&mut e, at, settled);
    e.retry_failed();
    pump(&mut e, clock(at));
    drive(&mut e, at, |e| e.control().ready);
    assert!(e.quiet().unwrap());
    let now = clock(at) + 60_000;
    for i in 0..20 {
        assert!(pump(&mut e, now + i).is_none());
    }
    assert!(e.control().quiet);
    assert_eq!(e.failed_runners().len(), 1);
    e.shutdown().unwrap();
}

fn projects(names: &[&str]) -> String {
    let projects: Vec<_> = names
        .iter()
        .map(|n| format!(r#"{{"name":"{n}","include":["*.test.mjs"],"node":"./{n}"}}"#))
        .collect();
    format!(
        r#"{{"nodeTest":[{}],"coverage":{{"enabled":false}}}}"#,
        projects.join(",")
    )
}

/// The review's B1: no gap was recorded when every Node was missing.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn every_project_without_its_node_ends_the_discovery() {
    for names in [&["one"][..], &["one", "two"]] {
        let t = Scratch::new(&format!("no-nodes-{}", names.len()));
        t.write("squeal.config.json", &projects(names));
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        let at = Instant::now();
        let due = e.listing_failure_due();
        drive(&mut e, at, |e| e.listing_failures() >= due);
        assert!(e.control().problem.is_some() && !e.control().ready);
        let failed = e.failed_runners();
        let named: Vec<_> = failed.iter().filter_map(|f| f.project.as_deref()).collect();
        assert_eq!(named, names);
        assert!(failed.iter().all(|f| f.reason.contains("Node executable")));
        // Nothing is listed, so nothing stored may stay current.
        assert!(e.withheld().covers("one") && e.withheld().covers("an older project"));
        let node = std::env::var_os("SQUEAL_NODE").unwrap();
        for name in names {
            std::os::unix::fs::symlink(&node, t.0.join("repo").join(name)).unwrap();
        }
        drive(&mut e, at, |e| {
            e.control().ready && e.failed_runners().is_empty()
        });
        assert!(e.withheld().is_empty());
        assert_eq!(e.status().files.len(), names.len());
        e.shutdown().unwrap();
    }
}

/// Another runner fails after the project was barred. Each keeps its reason.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_mix_of_failures_that_leaves_no_runner_names_each_reason() {
    let t = mixed("mix");
    t.write("squeal.config.json", &projects(&["one"]));
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let at = Instant::now();
    // Twice: the second discovery starts with every gap open.
    drive(&mut e, at, |e| e.listing_failures() >= 2);
    let failed = e.failed_runners();
    assert_eq!(failed[0].runner, "vitest");
    assert_eq!(failed[1].project.as_deref(), Some("one"));
    assert!(failed[1].reason.contains("Node executable"), "{failed:?}");
    e.shutdown().unwrap();
}

/// No host spec exists, so no slot could hold the failure.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn settings_without_a_runner_are_a_failure_with_and_without_an_engine() {
    use squeal_engine::assembly::{FailedRunner, NoRunner, ProcessProject};
    let t = Scratch::new("settings");
    let good = fs::read_to_string(t.0.join("repo/squeal.config.json")).unwrap();
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let at = Instant::now();
    drive(&mut e, at, |e| e.control().ready);
    let config = t.0.join("repo/squeal.config.json");
    fs::remove_file(&config).unwrap();
    fs::create_dir(&config).unwrap();
    let due = e.listing_failure_due();
    e.reconcile();
    drive(&mut e, at, |e| e.listing_failures() >= due);
    let failed = e.failed_runners();
    assert_eq!(failed.len(), 1);
    assert!(failed[0].text().starts_with("no runner could list"));
    assert!(e.withheld().covers("app") && e.control().failed_runners == 1);
    let mut reg = t.reg();
    reg.incarnation = "second".into();
    let error = WorktreeEngine::start(reg, Seed::default(), 0)
        .err()
        .unwrap();
    assert_eq!(NoRunner::of(&error), Some(failed[0].clone()));
    fs::remove_dir(&config).unwrap();
    t.write("squeal.config.json", &good);
    // Settings that load, with a runner that cannot be described.
    let mut reg = t.reg();
    reg.incarnation = "third".into();
    reg.processes.push(ProcessProject {
        project: "tool".into(),
        file: "tool.test".into(),
        argv: vec![],
    });
    let error = WorktreeEngine::start(reg, Seed::default(), 0)
        .err()
        .unwrap();
    let why = "invalid process project or argv".to_owned();
    assert_eq!(NoRunner::of(&error), Some(FailedRunner::every(why)));
    e.reconcile();
    drive(&mut e, at, |e| e.control().ready);
    assert!(e.failed_runners().is_empty() && e.withheld().is_empty());
    e.shutdown().unwrap();
}

/// 032-1248: any other reason that ends each try is named too, once it has
/// ended two. Before, status said for good that Squeal was still starting.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_reason_that_ends_two_listings_is_named_until_one_works() {
    let t = Scratch::new("repeated");
    super::scratch::git(&t, &["add", "-A"]);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let at = Instant::now();
    drive(&mut e, at, |e| e.control().ready);
    let index = t.0.join("repo/.git/index");
    let good = fs::read(&index).unwrap();
    fs::write(&index, "no index").unwrap();
    e.reconcile();
    drive(&mut e, at, |e| !e.failed_runners().is_empty());
    let failed = e.failed_runners();
    assert!(e.control().problem.unwrap().contains(&failed[0].reason));
    assert!(e.withheld().covers("app"));
    fs::write(&index, good).unwrap();
    e.reconcile();
    drive(&mut e, at, |e| {
        e.control().ready && e.failed_runners().is_empty()
    });
    assert!(e.withheld().is_empty());
    e.shutdown().unwrap();
}
