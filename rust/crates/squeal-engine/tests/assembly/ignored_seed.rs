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

// Copy each token before ack, as a writer would. Only expose committed
// membership and rows, never path ids or the membership of a later scan.
fn committed(e: &mut WorktreeEngine, wait_for_result: bool) -> Seed {
    let mut seed = Seed::default();
    until(|| {
        e.step(0, 1000).unwrap();
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        let Some((id, w)) = e.pending() else {
            return false;
        };
        let done = match w {
            Write::Revision(_) | Write::Kept(..) => false,
            Write::Inventory(_) => {
                let exact = e.inventory_inputs().unwrap();
                assert_eq!(e.inventory_inputs().unwrap(), exact);
                assert!(exact.names.iter().any(|name| name == LOCK.as_bytes()));
                seed.exact = Some(exact);
                !wait_for_result
            }
            Write::Results(r) => {
                assert_eq!(r.files[0].decision, Decision::Accepted);
                seed.observed = e.learned().cloned();
                true
            }
        };
        e.ack(id).unwrap();
        done
    });
    assert!(e.inventory_inputs().is_err());
    let ledger = e.ledger();
    seed.revision = ledger.number();
    assert_eq!(seed.exact.as_ref().unwrap().revision, seed.revision);
    seed.rows = ledger
        .present()
        .map(|id| {
            (
                ledger.paths().require(id).unwrap().to_vec(),
                ledger.record(id).unwrap().clone(),
            )
        })
        .collect();
    seed.rows.sort_by(|a, b| b.0.cmp(&a.0));
    if wait_for_result {
        let file = e.status().files.remove(0);
        assert!(file.current);
        seed.known.push((file.file, file.known.unwrap()));
    }
    seed
}

fn snapshot(t: &Scratch) -> Seed {
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let seed = committed(&mut e, false);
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

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn stopped_lock_recreation_matches_live() {
    let t = clean();
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    ready(&mut e);
    fs::remove_file(t.0.join("repo").join(LOCK)).unwrap();
    e.reconcile();
    let seed = committed(&mut e, true);
    assert_eq!(seed.revision, 1);
    assert!(!seed.rows.iter().any(|(name, _)| name == LOCK.as_bytes()));
    let id = e.ledger().paths().lookup(LOCK.as_bytes()).unwrap();
    assert_eq!(e.ledger().hash(id), Content::Absent);

    t.write(LOCK, INITIAL);
    e.reconcile();
    assert_edit(&mut e, 2);
    let key = e.status().files[0].key.clone();
    e.shutdown().unwrap();

    // Replay the same acknowledged checkpoint, first with no change.
    fs::remove_file(t.0.join("repo").join(LOCK)).unwrap();
    let mut reg = t.reg();
    reg.incarnation = "unchanged".into();
    let mut unchanged = WorktreeEngine::start(reg, seed.clone(), 0).unwrap();
    let id = unchanged.ledger().paths().lookup(LOCK.as_bytes()).unwrap();
    assert_eq!(unchanged.ledger().hash(id), Content::Unknown);
    ready(&mut unchanged);
    assert_eq!(unchanged.ledger().hash(id), Content::Absent);
    assert_eq!(unchanged.status().revision, 1);
    assert!(unchanged.status().files[0].current);
    assert!(pump(&mut unchanged, 0).is_none());
    assert!(unchanged.active_tier().is_none());
    unchanged.shutdown().unwrap();

    t.write(LOCK, INITIAL);
    let mut restored = restart(&t, seed);
    let id = restored.ledger().paths().lookup(LOCK.as_bytes()).unwrap();
    until(|| {
        restored.step(0, 1000).unwrap();
        let Some((token, Write::Revision(stage))) = restored.pending() else {
            return false;
        };
        let added = stage
            .changes()
            .iter()
            .any(|c| c.path == id && c.old_hash.is_none() && c.new_hash.is_some() && c.ignored);
        assert_eq!(restored.ledger().hash(id), Content::Unknown);
        restored.ack(token).unwrap();
        added
    });
    assert!(matches!(restored.ledger().hash(id), Content::Present(_)));
    assert_edit(&mut restored, 2);
    assert_eq!(restored.status().files[0].key, key);
    assert!(restored.status().files[0].current);
    restored.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn missing_row_without_prior_membership_is_first_discovery() {
    let t = clean();
    fs::remove_file(t.0.join("repo").join(LOCK)).unwrap();
    let mut seed = snapshot(&t);
    seed.exact = None;
    seed.revision = 8;
    t.write(LOCK, INITIAL);
    lookup_only(restart(&t, seed), 8);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn mismatched_input_inventory_cannot_prove_absence() {
    let t = clean();
    let mut seed = snapshot(&t);
    seed.revision += 1;
    assert!(WorktreeEngine::start(t.reg(), seed, 0).is_err());
    let mut seed = snapshot(&t);
    seed.exact.as_mut().unwrap().worktree = "other".into();
    assert!(WorktreeEngine::start(t.reg(), seed, 0).is_err());
}
