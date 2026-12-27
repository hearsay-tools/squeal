use super::*;

#[test]
fn the_clone_limit_is_the_most_that_host_slots_can_be() {
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&root);
    let cpus = std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(2);
    assert_eq!(d.call("stats", &[])["capacity"]["limit"], cpus as i64);
    d.shutdown();
}

#[test]
fn shutdown_includes_final_drained_counters() {
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&root);
    let reply = d.call("shutdown", &[]);
    assert_eq!(reply["drained"].as_bool(), Some(true));
    for name in ["main", "code", "lint"] {
        let stats = &reply["writers"][name];
        assert_eq!(stats["closed"].as_bool(), Some(true));
        assert_eq!(stats["depth"], 0);
        assert_eq!(stats["committedChanges"], 0);
        assert_eq!(stats["holdsOver250ms"], 0);
    }
    d.wait_shutdown();
}

#[test]
fn holds_distinguish_rollback_and_queue_wait_from_busy_begin() {
    use squeal_daemon::{
        scratch::Scratch,
        writer::{Completion, Job, Priority, Writers},
    };
    use squeal_store::StoreKind;
    use std::time::{Duration, Instant};
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let scratch = Scratch::initialize(&root).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let w = writers.writer(StoreKind::Main);
    let end = Instant::now() + Duration::from_secs(5);
    let other = rusqlite::Connection::open(scratch.database(StoreKind::Main).unwrap()).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let job = || Job::new("root", Priority::Edit, |_| Ok(()));
    assert!(matches!(
        w.submit(job()).unwrap().wait_until(end),
        Completion::RolledBack { .. }
    ));
    other.execute_batch("ROLLBACK").unwrap();
    let ticket = w
        .submit(Job::new("root", Priority::Edit, |tx| {
            tx.execute_batch("CREATE TEMP TABLE probe(x); INSERT INTO probe VALUES(1)")?;
            std::thread::sleep(Duration::from_millis(270));
            Err::<(), _>(rusqlite::Error::InvalidQuery)
        }))
        .unwrap();
    let fence = w.fence("root").unwrap();
    assert!(matches!(
        ticket.wait_until(end),
        Completion::RolledBack { .. }
    ));
    assert!(matches!(fence.wait_until(end), Completion::Committed(())));
    assert_eq!(w.stats().committed_changes, 0);
    assert!(matches!(
        w.submit(Job::new("root", Priority::Edit, |tx| tx.execute_batch(
            "CREATE TEMP TABLE probe(x); INSERT INTO probe VALUES(1),(2)"
        )))
        .unwrap()
        .wait_until(end),
        Completion::Committed(())
    ));
    writers.close().unwrap();
    let s = w.stats();
    assert_eq!(s.committed_changes, 2);
    assert!(s.busy_attempts > 0 && !s.busy.is_zero());
    assert!(s.wait > Duration::from_millis(250));
    assert_eq!(s.holds_over_250ms, 1);
    assert_eq!(s.write_holds_over_250ms, 1);
    assert_eq!(s.write_max_hold, s.max_hold);
    assert!(s.recent_holds[0].rollback);
    assert_eq!(s.max_hold, s.recent_holds[0].duration);
}

use squeal_json::Value;
use std::{path::Path, process::Command};

fn invoke(d: &Daemon, op: &str, root: &str, id: &str, args: &[&str], exit: i32) -> String {
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_squeal-dev"))
            .env_clear()
            .arg(op)
            .arg(&d.root)
            .args([&d.server, root, id])
            .args(args)
            .output()
    };
    // Without a wait a fresh status says "stale", 3, while the tree moves.
    let once = op != "bench-status" || !args.contains(&"--fresh") || args.contains(&"--wait");
    let out = crate::late::beside_edit(|| {
        let out = run()?;
        if once || exit == 3 || out.status.code() != Some(3) {
            return Ok(out);
        }
        let moved = String::from_utf8_lossy(&out.stdout).into_owned();
        Err(std::io::Error::new(std::io::ErrorKind::WouldBlock, moved))
    });
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        out.status.code(),
        Some(exit),
        "{op} {args:?}: {text} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    text
}
fn json(d: &Daemon, op: &str, root: &str, id: &str, args: &[&str], exit: i32) -> Value {
    squeal_json::parse(&invoke(d, op, root, id, args, exit)).unwrap()
}
const ALL: &[&str] = &["--all", "--wait", "--timeout-ms", "20000"];
#[test]
#[ignore = "requires explicit Node and pnpm install"]
fn checkpoint_rekeys_named_wait_recovers_and_peer_inherits() {
    let tmp = repo();
    let path = tmp.path().join("repo").canonicalize().unwrap();
    let root = path.to_str().unwrap();
    // Keep x unrun after an edit until the named wait explicitly promotes it.
    fs::write(
        path.join("squeal.config.json"),
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
        "checks":[{"name":"manual","runner":"nodeTest","tests":["**/x.test.mjs"],"at":"manual"}],
        "coverage":{"enabled":false},"lint":{"enabled":false}
    }"#,
    )
    .unwrap();
    let helper = path.join("helper.mjs");
    fs::write(&helper, "export default true;").unwrap();
    fs::write(path.join("x.test.mjs"),"import test from 'node:test'; import ok from './helper.mjs'; test('one',()=>{if(!ok) throw Error('bad')});").unwrap();
    fs::write(
        path.join("y.test.mjs"),
        "import test from 'node:test'; test('two',()=>{});",
    )
    .unwrap();
    git(&path, &["add", "."]);
    git(
        &path,
        &[
            "-c",
            "user.email=t@example.org",
            "-c",
            "user.name=T",
            "commit",
            "-qm",
            "files",
        ],
    );
    git(&path, &["worktree", "add", "-q", "--detach", "../peer"]);
    let peer = path.parent().unwrap().join("peer");
    for r in [&path, &peer] {
        fs::create_dir(r.join("node_modules")).unwrap();
    }
    let d = Daemon::init_short_idle(&path);
    let reg = d.register(root, None, false);
    let id = reg["registration"].as_str().unwrap();
    let timeout = json(
        &d,
        "bench-run",
        root,
        id,
        &["--all", "--wait", "--timeout-ms", "0"],
        3,
    );
    assert_eq!(timeout["timedOut"].as_bool(), Some(true));
    invoke(
        &d,
        "bench-run",
        root,
        id,
        &["--all", "--wait", "--fresh"],
        3,
    );
    let cold = json(&d, "bench-run", root, id, ALL, 0);
    assert_eq!(cold["passed"], 2);
    assert_eq!(cold["executed"], 2);
    let peer = peer.to_str().unwrap();
    let reg = d.register(peer, None, false);
    let peer_id = reg["registration"].as_str().unwrap();
    let warm = json(&d, "bench-run", peer, peer_id, ALL, 0);
    assert_eq!(warm["inherited"], 2);
    assert_eq!(warm["executed"], 0);
    let trace = d.call("status", &[peer, peer_id])["trace"].clone();
    assert_eq!(trace["inheritedFiles"], 2);
    assert_eq!(trace["executedFiles"], 0);
    assert!(trace["firstResultCommitMs"].is_null());
    assert!(!trace["firstFreshVisibilityMs"].is_null());
    let wait_args = ["--wait", "20000", "helper.mjs", "--json"];
    let named = |exit| json(&d, "bench-status", root, id, &wait_args, exit);
    let stale = json(&d, "bench-status", root, peer_id, &wait_args, 3);
    assert_eq!(stale["wait"]["outcome"], "stale");
    let missing = json(
        &d,
        "bench-status",
        root,
        id,
        &["--wait", "10000", "--json", "--", "unrelated"],
        3,
    );
    assert_eq!(missing["wait"]["result"], "unknown");
    let pass = named(0);
    assert_eq!(pass["selection"]["tests"].as_array().unwrap().len(), 1);
    assert_eq!(pass["wait"]["result"], "pass");
    let snapshot = json(&d, "bench-status", root, id, &["--json"], 0);
    assert_eq!(snapshot["schemaVersion"], 1);
    assert_eq!(snapshot["daemon"]["state"], "alive");
    assert!(invoke(&d, "bench-status", root, id, &[], 0).contains("Known failures"));
    let stale = |flags: &[&str]| {
        let json_flags = [flags, &["--json"]].concat();
        let snapshot = json(&d, "bench-status", root, id, &json_flags, 3);
        assert_eq!(snapshot["schemaVersion"], 1);
        assert_eq!(snapshot["available"].as_bool(), Some(false));
        assert_eq!(snapshot["reason"], "stale");
        let text = invoke(&d, "bench-status", root, id, flags, 3);
        assert_eq!(
            text.trim(),
            "status unavailable (owner quiet or not current)"
        );
    };
    wait(|| d.call("status", &[root, id])["observation"]["quiet"].as_bool() == Some(true));
    stale(&[]);
    let fresh = json(&d, "bench-status", root, id, &["--fresh", "--json"], 0);
    assert_eq!(fresh["available"].as_bool(), Some(true));
    assert_eq!(fresh["daemon"]["state"], "alive");
    assert_eq!(fresh["revision"], snapshot["revision"]);
    wait(|| d.call("status", &[root, id])["observation"]["quiet"].as_bool() == Some(true));
    let text = invoke(&d, "bench-status", root, id, &["--fresh"], 0);
    assert!(
        text.contains("Known failures: 0; all 2 test files current"),
        "{text}"
    );
    fs::write(&helper, "export default false;").unwrap();
    stale(&["--fresh"]);
    stale(&[]);
    let bad = named(1);
    assert_eq!(bad["wait"]["result"], "fail");
    let failed = json(&d, "bench-run", root, id, ALL, 1);
    assert_eq!(failed["failed"], 1);
    json(&d, "bench-status", root, id, &["--json"], 1);
    json(&d, "bench-status", root, id, &["--fresh", "--json"], 1);
    fs::write(&helper, "export default true; // fixed").unwrap();
    let fixed = named(0);
    assert_eq!(fixed["wait"]["outcome"], "settled");
    assert!(fixed["status"]["revision"].as_i64() > bad["status"]["revision"].as_i64());
    d.shutdown();
    assert!(!path.join(".git/squeal").exists());
}

#[test]
#[ignore = "requires explicit Node and pnpm install"]
fn analysis_waits_for_code_and_oxlint_on_each_revision() {
    use std::os::unix::fs::symlink;
    let tmp = repo();
    let path = tmp.path().join("repo").canonicalize().unwrap();
    let root = path.to_str().unwrap();
    fs::create_dir(path.join("node_modules")).unwrap();
    let ox = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/oxlint");
    symlink(ox.canonicalize().unwrap(), path.join("node_modules/oxlint")).unwrap();
    fs::write(path.join(".gitignore"), "node_modules/\n").unwrap();
    fs::write(path.join("package.json"), "{}").unwrap();
    fs::write(
        path.join(".oxlintrc.json"),
        r#"{"rules":{"no-debugger":"error"}}"#,
    )
    .unwrap();
    fs::write(path.join("squeal.config.json"),r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"lint":{"enabled":true,"tools":["oxlint"],"include":["*.js"]}}"#).unwrap();
    fs::write(path.join("case.js"), "debugger;").unwrap();
    fs::write(
        path.join("x.test.mjs"),
        "import test from 'node:test'; test('x',()=>{});",
    )
    .unwrap();
    let d = Daemon::init_short_idle(&path);
    let reg = d.register(root, None, false);
    let id = reg["registration"].as_str().unwrap();
    let run = |exit| {
        json(
            &d,
            "bench-run",
            root,
            id,
            &[
                "--all",
                "--wait",
                "--settle-analysis",
                "--timeout-ms",
                "20000",
            ],
            exit,
        )
    };
    let bad = run(1);
    assert!(bad["code"]["measures"].as_object().is_some());
    assert_eq!(bad["lint"]["fail"], 1);
    let named = json(
        &d,
        "bench-status",
        root,
        id,
        &["--wait", "10000", "case.js", "--json"],
        1,
    );
    assert_eq!(named["selection"]["lint"].as_array().unwrap().len(), 1);
    // Hold the lint writer across a source-only edit. The tests are still
    // current, but analysis cannot publish the new revision until rollback.
    let lint =
        rusqlite::Connection::open(d.scratch.database(squeal_store::StoreKind::Lint).unwrap())
            .unwrap();
    lint.execute_batch("BEGIN IMMEDIATE").unwrap();
    fs::write(path.join("case.js"), "console.log(1);").unwrap();
    let live = json(&d, "bench-status", root, id, &["--fresh", "--json"], 0);
    assert!(live["revision"].as_i64() > bad["revision"].as_i64());
    lint.execute_batch("ROLLBACK").unwrap();
    let good = run(0);
    for key in ["code", "lint"] {
        assert_eq!(good[key]["revision"], good["revision"]);
        assert_eq!(good[key]["pending"].as_bool(), Some(false));
    }
    wait(|| d.call("status", &[root, id])["observation"]["quiet"].as_bool() == Some(true));
    let fresh = json(&d, "bench-status", root, id, &["--fresh", "--json"], 0);
    assert_eq!(fresh["revision"], good["revision"]);
    d.shutdown();
}

#[path = "wide.rs"]
mod wide;
