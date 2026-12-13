use super::*;
use squeal_engine::revision::Content;

const LOCK: &str = "node_modules/.package-lock.json";
const INITIAL: &str = r#"{"lockfileVersion":3,"packages":{}}"#;
const CHANGED: &str = r#"{"lockfileVersion":3,"packages":{"node_modules/x":{"version":"1.0.0"}}}"#;

fn clean() -> Scratch {
    let t = Scratch::new("npm");
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}"#,
    );
    t.write(".gitignore", "node_modules/\n");
    fs::create_dir(t.0.join("repo/node_modules")).unwrap();
    t.write(LOCK, INITIAL);
    for args in [
        &["add", "."][..],
        &["commit", "-qm", "clean"],
        &["status", "--short"],
    ] {
        let output = Command::new("/usr/bin/git")
            .current_dir(t.0.join("repo"))
            .env_clear()
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(["-c", "user.name=test", "-c", "user.email=test@example.org"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success() && output.stdout.is_empty(),
            "{output:?}"
        );
    }
    t
}

fn ready(e: &mut WorktreeEngine) {
    until(|| {
        assert!(pump(e, 0).is_none());
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        e.status().ready
    });
}

fn snapshot(t: &Scratch) -> Seed {
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    ready(&mut e);
    let ledger = e.ledger();
    let seed = Seed {
        revision: ledger.number(),
        rows: ledger
            .present()
            .map(|id| {
                (
                    ledger.paths().require(id).unwrap().to_vec(),
                    ledger.record(id).unwrap().clone(),
                )
            })
            .collect(),
        ..Seed::default()
    };
    e.shutdown().unwrap();
    seed
}

fn restart(t: &Scratch, seed: Seed) -> WorktreeEngine {
    let mut reg = t.reg();
    reg.incarnation = "restart".into();
    WorktreeEngine::start(reg, seed, 0).unwrap()
}

fn lookup_only(mut e: WorktreeEngine, revision: i64) {
    ready(&mut e);
    let ledger = e.ledger();
    let id = ledger.paths().lookup(LOCK.as_bytes()).unwrap();
    assert!(matches!(ledger.hash(id), Content::Present(_)));
    let status = e.status();
    pump(&mut e, 0);
    assert_eq!(
        (
            status.revision,
            status.files[0].phase,
            e.active_tier().is_some()
        ),
        (revision, None, false)
    );
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn cold_ignored_lock_is_lookup_only() {
    let t = clean();
    lookup_only(
        WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap(),
        0,
    );
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn restored_ignored_lock_is_lookup_only() {
    let t = clean();
    let seed = snapshot(&t);
    let revision = seed.revision;
    lookup_only(restart(&t, seed), revision);
}

fn assert_edit(e: &mut WorktreeEngine, revision: i64) {
    ready(e);
    assert_eq!(e.status().revision, revision);
    assert_eq!(e.status().files[0].phase, Some(Phase::Queued));
    let batch = result(e, 0);
    assert_eq!(batch.files[0].decision, Decision::Accepted);
    assert_eq!(e.status().revision, revision);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn ignored_lock_edit_and_removal_dispatch() {
    let t = clean();
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    ready(&mut e);
    let revision = e.status().revision;
    t.write(LOCK, CHANGED);
    e.reconcile();
    assert_edit(&mut e, revision + 1);
    fs::remove_file(t.0.join("repo").join(LOCK)).unwrap();
    e.reconcile();
    assert_edit(&mut e, revision + 2);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn ignored_lock_changed_while_stopped_dispatches_once() {
    let t = clean();
    let seed = snapshot(&t);
    let revision = seed.revision;
    t.write(LOCK, CHANGED);
    let mut e = restart(&t, seed);
    assert_edit(&mut e, revision + 1);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn edit_after_discovery_read_before_ack_dispatches() {
    let t = clean();
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        e.step(0, 1000).unwrap();
        let Some((token, write)) = e.pending() else {
            return false;
        };
        let Write::Revision(stage) = write else {
            panic!("expected lock discovery before inventory")
        };
        let ledger = e.ledger();
        if let Some(id) = ledger.paths().lookup(LOCK.as_bytes())
            && stage
                .updates()
                .iter()
                .any(|u| u.path == id && u.record.is_some())
        {
            assert_eq!(ledger.hash(id), Content::Unknown);
            t.write(LOCK, CHANGED);
            e.reconcile();
            e.step(0, 1000).unwrap();
            assert_eq!(e.pending().unwrap().0, token);
            assert_eq!(e.ledger().hash(id), Content::Unknown);
            e.ack(token).unwrap();
            assert!(matches!(e.ledger().hash(id), Content::Present(_)));
            return true;
        }
        e.ack(token).unwrap();
        false
    });
    assert_edit(&mut e, 1);
    e.shutdown().unwrap();
}
