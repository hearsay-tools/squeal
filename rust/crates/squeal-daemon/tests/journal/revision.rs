use super::fixture::*;
use squeal_daemon::{
    ledger, results,
    writer::{Completion, Job, Priority},
};
use squeal_engine::{
    assembly::Write,
    install::DiskInstall,
    outcomes::{Decision, Outcome},
};
use squeal_keys::packages::installed_dependencies;
use std::fs;

fn reader(repo: &Repo, id: &str, old: &str, expected: &str) {
    repo.reader("journal/read.mjs", &[id, old, expected]);
}

// A real I/O error. Unfinished JSON now leaves the last policy in force.
fn unreadable(config: &std::path::Path) {
    fs::remove_file(config).unwrap();
    fs::create_dir(config).unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn unreadable_config_cannot_keep_a_pass_current_without_inventory() {
    let repo = Repo::live(PASS, true);
    let config = repo.root.join("squeal.config.json");
    let good = fs::read(&config).unwrap();
    let mut peer = repo.at(&repo.linked(), "linked");
    assert!(settle(&mut peer).is_empty());
    let mut j = repo.start("owner");
    assert!(settle(&mut j).is_empty());
    let id = j.engine().worktree().to_owned();
    let original = j.engine().status().files.remove(0);
    let old = &original.key;
    assert_eq!(peer.engine().status().files[0].key, *old);
    reader(&repo, &id, old, "pass");
    fs::write(repo.root.join("x.test.mjs"), "throw Error('broken');").unwrap();
    unreadable(&config);
    j.engine_mut().reconcile();
    j.engine_mut().step(1, 1000).unwrap();
    let (_, Write::Revision(stage)) = j.engine().pending().unwrap() else {
        panic!()
    };
    assert_eq!(stage.number(), Some(1));
    assert_eq!(stage.changes().len(), 2);
    repo.rollback(&mut j);
    assert_eq!(repo.read(|tx| ledger::load(tx, &id)).revision, 0);
    reader(&repo, &id, old, "pass");
    assert!(commit(&mut j).is_empty());
    assert_eq!(repo.read(|tx| ledger::load(tx, &id)).revision, 1);
    reader(&repo, &id, old, "unknown");
    j.engine_mut().step(1, 1000).unwrap();
    assert!(j.engine().control().problem.is_some());
    assert!(!j.engine().status().files[0].current);
    assert!(j.engine().pending().is_none());
    j.retire().unwrap();
    reader(&repo, &id, old, "unknown");
    reader(&repo, peer.engine().worktree(), old, "pass");
    peer.retire().unwrap();

    fs::remove_dir(&config).unwrap();
    fs::write(config, good).unwrap();
    let mut repaired = repo.start("repaired");
    ready(&mut repaired);
    let file = repaired.engine().status().files.remove(0);
    assert_ne!(file.key, *old);
    assert!(!file.current);
    assert_eq!(file.known, original.known);
    reader(&repo, &id, old, "stale");
    repaired.engine_mut().hold_until(None);
    assert!(!settle(&mut repaired).is_empty());
    let known = repaired.engine().status().files.remove(0).known.unwrap();
    assert!(known.states.iter().any(|s| s.outcome == Outcome::Fail));
    reader(&repo, &id, old, "fail");
    repaired.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn listing_only_pass_revokes_without_ledger_movement() {
    let repo = Repo::live(PASS, true);
    fs::write(repo.root.join(".gitignore"), "node_modules/\nother/*\n").unwrap();
    let dir = repo.root.join("other");
    fs::create_dir(&dir).unwrap();
    // Seed a recorded directory reader; its ignored entries have no ledger rows.
    repo.fault_db()
        .execute(
            "INSERT INTO meta(key,value) VALUES ('observed.app',?)",
            [r#"{"x.test.mjs":["other/"]}"#],
        )
        .unwrap();
    let mut j = repo.start("owner");
    assert!(settle(&mut j).is_empty());
    let id = j.engine().worktree().to_owned();
    let original = j.engine().status().files.remove(0);
    let before = repo.read(|tx| ledger::load(tx, &id)).cursor;
    // A setup check can share the path, but has no file key.
    let db = repo.fault_db();
    db.execute(
        "INSERT INTO checks(kind,project,test_path,full_name,templated,first_seen_at)
         VALUES ('setup','app','x.test.mjs','',0,1000)",
        [],
    )
    .unwrap();
    let setup = db.last_insert_rowid();
    db.execute(
        "INSERT INTO main.known_states(worktree_id,check_id,outcome,validity)
         VALUES (?,?,'pass','current')",
        rusqlite::params![id, setup],
    )
    .unwrap();
    drop(db);
    fs::write(dir.join("entry"), "new").unwrap();
    j.engine_mut().reconcile();
    j.engine_mut().step(1, 1000).unwrap();
    let (_, Write::Revision(stage)) = j.engine().pending().unwrap() else {
        panic!()
    };
    assert!(stage.number().is_none() && stage.touched().is_empty());
    assert!(j.engine().pending_pass_changed());
    repo.rollback(&mut j);
    reader(&repo, &id, &original.key, "pass");
    assert!(commit(&mut j).is_empty());
    assert_eq!(repo.read(|tx| ledger::load(tx, &id)).cursor, before);
    reader(&repo, &id, &original.key, "unknown");
    let validity: String = repo.read(|tx| {
        tx.query_row(
            "SELECT validity FROM known_states WHERE worktree_id=? AND check_id=?",
            rusqlite::params![id, setup],
            |row| row.get(0),
        )
    });
    assert_eq!(validity, "current");
    ready(&mut j);
    let file = j.engine().status().files.remove(0);
    assert_ne!(file.key, original.key);
    assert!(!file.current);
    assert_eq!(file.known, original.known);
    j.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn accepted_result_held_across_revocation_is_only_history() {
    let repo = Repo::live(PASS, true);
    let mut first = repo.start("first");
    result(&mut first);
    let run = first.engine().pending_run().unwrap();
    assert_eq!(run.batch.files[0].decision, Decision::Accepted);
    let old = run.batch.files[0].key.clone();
    let provenance = run.batch.run.clone();
    let late = results::capture(first.engine()).unwrap();
    first.retire().unwrap();
    fs::write(repo.root.join("x.test.mjs"), "throw Error('later');").unwrap();
    let mut next = repo.start("next");
    let id = next.engine().worktree().to_owned();
    next.engine_mut().step(0, 1000).unwrap();
    assert!(commit(&mut next).is_empty());
    assert_eq!(next.engine().control().revision, 1);
    // Fault injection: bypass the incarnation fence with an actual accepted
    // batch for A. The result writer itself must not make it current again.
    let mut ticket = repo
        .writer
        .submit(Job::new(id.clone(), Priority::Edit, move |tx| {
            results::apply(tx, &late)
        }))
        .unwrap();
    until(|| match ticket.poll() {
        None => false,
        Some(Completion::Committed(notes)) if notes.is_empty() => true,
        other => panic!("{other:?}"),
    });
    // With 404, the restart's withdrawal keeps the owed row (NULL, queued),
    // and the late pass is hidden with all others up to the next inventory.
    assert_eq!(
        repo.read(|tx| tx.query_row(
            "SELECT key IS NULL, pending FROM test_file_keys WHERE worktree_id=?",
            [&id],
            |r| Ok((r.get::<_, bool>(0)?, r.get::<_, Option<String>>(1)?))
        )),
        (true, Some("queued".into()))
    );
    repo.reader("journal/handover/pending.mjs", &[&id, &old, "withdrawn"]);
    assert_eq!(repo.read(|tx| results::load(tx, &id))[0].1.run, provenance);
    next.retire().unwrap();
    let mut restored = repo.start("restored");
    ready(&mut restored);
    assert!(!restored.engine().status().files[0].current);
    // 032-394: `first` retired before its batch committed, so x is owed. The
    // restored inventory proves the edit a miss at a new key and keeps the
    // debt queued there; TS classifies the late pass `pending`, not current.
    let row = || {
        repo.read(|tx| {
            tx.query_row(
                "SELECT key,pending FROM test_file_keys WHERE worktree_id=?",
                [&id],
                |r| {
                    Ok((
                        r.get::<_, Option<String>>(0)?,
                        r.get::<_, Option<String>>(1)?,
                    ))
                },
            )
        })
    };
    let (moved, pending) = row();
    let moved = moved.unwrap();
    assert_ne!(moved, old);
    assert_eq!(pending.as_deref(), Some("queued"));
    repo.reader("journal/handover/pending.mjs", &[&id, &old, "moved"]);
    restored.retire().unwrap();
    assert_eq!(row(), (Some(moved.clone()), Some("queued".into())));
    // Control without demand at the moved key: the same history is stale.
    let ticket = repo.writer.submit(Job::new(id.clone(), Priority::Edit, {
        let id = id.clone();
        move |tx| {
            tx.execute(
                "UPDATE main.test_file_keys SET pending=NULL WHERE worktree_id=?",
                [&id],
            )?;
            results::reclassify(tx, &id, &[])
        }
    }));
    let mut ticket = ticket.unwrap();
    until(|| match ticket.poll() {
        None => false,
        Some(Completion::Committed(())) => true,
        other => panic!("{other:?}"),
    });
    assert_eq!(row(), (Some(moved), None));
    reader(&repo, &id, &old, "stale");
    assert_eq!(repo.read(|tx| results::load(tx, &id))[0].1.run, provenance);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn failure_after_state_update_rolls_back_the_whole_revision() {
    let repo = Repo::live(PASS, true);
    let mut j = repo.start("owner");
    assert!(settle(&mut j).is_empty());
    let id = j.engine().worktree().to_owned();
    let old = j.engine().status().files.remove(0).key;
    let before = repo.read(|tx| ledger::load(tx, &id));
    assert!(before.exact.is_some());
    let mut ticket = repo
        .writer
        .submit(Job::new(id.clone(), Priority::Ledger, |tx| {
            tx.execute_batch(
                "CREATE TEMP TRIGGER fault AFTER INSERT ON main.meta
             WHEN NEW.key GLOB 'dev.withdrawn.*'
             BEGIN SELECT RAISE(ABORT,'revocation failed'); END;",
            )
        }))
        .unwrap();
    until(|| match ticket.poll() {
        None => false,
        Some(Completion::Committed(())) => true,
        other => panic!("{other:?}"),
    });
    fs::write(repo.root.join("x.test.mjs"), "throw Error('new');").unwrap();
    j.engine_mut().reconcile();
    j.engine_mut().step(1, 1000).unwrap();
    until(|| match j.poll(1000) {
        Ok(squeal_daemon::journal::Progress::Pending) => false,
        Err(e) if e.to_string().contains("revocation failed") => true,
        Err(e) => panic!("unexpected revision error: {e}"),
        Ok(_) => panic!("acknowledged a failed revision"),
    });
    assert_eq!(j.engine().control().revision, 0);
    j.retire().unwrap();
    let after = repo.read(|tx| ledger::load(tx, &id));
    assert_eq!(after.revision, 0);
    assert_eq!(after.cursor, before.cursor);
    assert_eq!(after.exact, before.exact);
    reader(&repo, &id, &old, "pass");
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn quiet_install_wake_revokes_even_without_ledger_movement() {
    let repo = Repo::live(PASS, true);
    fs::write(repo.root.join(".gitignore"), "node_modules/\npatches/\n").unwrap();
    fs::create_dir(repo.root.join("patches")).unwrap();
    let patch = repo.root.join("patches/a.patch");
    fs::write(&patch, "old").unwrap();
    fs::write(
        repo.root.join("node_modules/.package-lock.json"),
        r#"{"lockfileVersion":3,"packages":{}}"#,
    )
    .unwrap();
    let mut j = repo.start("owner");
    assert!(settle(&mut j).is_empty());
    let id = j.engine().worktree().to_owned();
    let old = j.engine().status().files.remove(0).key;
    assert!(j.engine_mut().quiet().unwrap());
    let before = repo.read(|tx| ledger::load(tx, &id)).cursor;
    fs::write(patch, "new").unwrap();
    j.engine_mut().step(30001, 31001).unwrap();
    assert!(!j.engine().control().quiet);
    assert!(commit(&mut j).is_empty());
    assert_eq!(repo.read(|tx| ledger::load(tx, &id)).cursor, before);
    reader(&repo, &id, &old, "unknown");
    j.retire().unwrap();
    let mut restarted = repo.start("again");
    ready(&mut restarted);
    let file = restarted.engine().status().files.remove(0);
    assert_ne!(file.key, old);
    assert!(!file.current);
    restarted.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn narrow_revision_withdraws_one_and_inventory_rechecks_after_external_damage() {
    let repo = Repo::live(PASS, true);
    for i in 0..7 {
        fs::write(repo.root.join(format!("{i}.test.mjs")), PASS).unwrap();
    }
    let mut j = repo.start("owner");
    drive(&mut j, |j| {
        j.engine().control().ready && j.engine().status().files.iter().all(|f| f.current)
    });
    assert_eq!(j.engine().status().files.len(), 8);
    fs::write(repo.root.join("x.test.mjs"), format!("{PASS}\n// edit")).unwrap();
    assert!(!j.engine_mut().confirm_inputs(1000).unwrap());
    assert_eq!(j.engine().pending_withdrawal().unwrap().len(), 1);
    assert!(commit(&mut j).is_empty());
    let db = repo.fault_db();
    let withdrawn: String = db
        .query_row(
            "SELECT group_concat(path) FROM test_file_keys WHERE key IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(withdrawn, "x.test.mjs");
    assert_eq!(db.execute("UPDATE main.known_states SET summary='damage' WHERE check_id IN (SELECT id FROM checks WHERE test_path='1.test.mjs' AND kind='test')", []).unwrap(), 1);
    ready(&mut j);
    let current: i64 = db.query_row("SELECT count(*) FROM known_states s JOIN checks c ON c.id=s.check_id WHERE validity='current' AND c.kind='file'", [], |r| r.get(0)).unwrap();
    assert_eq!(
        current, 6,
        "edited file and damaged sibling must not be current"
    );
    j.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn review_patch_and_edit_withdraws_all_before_discovery_and_inventory_retry() {
    install_and_edit(Install::Patch, false, false);
    install_and_edit(Install::Patch, false, true);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn reconcile_pnpm_graph_drift() {
    install_and_edit(Install::Pnpm, false, false);
    install_and_edit(Install::Pnpm, false, true);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn confirm_pnpm_graph_drift() {
    install_and_edit(Install::Pnpm, true, false);
    install_and_edit(Install::Pnpm, true, true);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn reconcile_npm_scan_drift() {
    install_and_edit(Install::Npm, false, false);
    install_and_edit(Install::Npm, false, true);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn confirm_npm_scan_drift() {
    install_and_edit(Install::Npm, true, false);
    install_and_edit(Install::Npm, true, true);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn reconcile_npm_manifest_after_new_runtime_import() {
    install_and_edit(Install::Manifest, false, false);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn reconcile_npm_manifest_after_new_runtime_import_with_broken_discovery() {
    install_and_edit(Install::Manifest, false, true);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn confirm_npm_manifest_after_new_runtime_import() {
    install_and_edit(Install::Manifest, true, false);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn confirm_npm_manifest_after_new_runtime_import_with_broken_discovery() {
    install_and_edit(Install::Manifest, true, true);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn confirm_dangling_npm_link_with_unchanged_opaque_key() {
    install_and_edit(Install::Dangling, true, false);
}

enum Install {
    Patch,
    Pnpm,
    Npm,
    Manifest,
    Dangling,
}

fn install_and_edit(install: Install, confirm: bool, break_discovery: bool) {
    let repo = Repo::live(PASS, true);
    let modules = repo.root.join("node_modules");
    let (path, before, after) = match install {
        Install::Patch => {
            fs::write(repo.root.join(".gitignore"), "node_modules/\npatches/\n").unwrap();
            fs::create_dir(repo.root.join("patches")).unwrap();
            fs::write(
                modules.join(".package-lock.json"),
                r#"{"lockfileVersion":3,"packages":{}}"#,
            )
            .unwrap();
            (repo.root.join("patches/a.patch"), "old", Some("new"))
        }
        Install::Pnpm => {
            fs::create_dir(modules.join(".pnpm")).unwrap();
            fs::write(
                modules.join(".pnpm/lock.yaml"),
                "lockfileVersion: '9.0'\nimporters:\n  .: {}\n",
            )
            .unwrap();
            (
                modules.join(".modules.yaml"),
                r#"{"nodeLinker":"isolated","virtualStoreDir":".pnpm"}"#,
                Some(r#"{"nodeLinker":"hoisted","virtualStoreDir":".pnpm"}"#),
            )
        }
        Install::Dangling => {
            fs::create_dir_all(modules.join(".real/lib")).unwrap();
            std::os::unix::fs::symlink(".real", modules.join("p")).unwrap();
            fs::write(
                modules.join("p/package.json"),
                r#"{"name":"p","version":"1.0.0","main":"lib/index.js"}"#,
            )
            .unwrap();
            (
                modules.join("p/lib/index.js"),
                "require('node:child_process'); module.exports = 1;",
                None,
            )
        }
        Install::Npm | Install::Manifest => {
            fs::create_dir(modules.join("p")).unwrap();
            fs::write(
                modules.join("p/package.json"),
                r#"{"name":"p","version":"1.0.0","main":"index.js"}"#,
            )
            .unwrap();
            (
                modules.join("p/index.js"),
                "module.exports = 1;",
                Some("require('node:child_process'); module.exports = 2;"),
            )
        }
    };
    fs::write(&path, before).unwrap();
    if matches!(
        install,
        Install::Npm | Install::Manifest | Install::Dangling
    ) {
        fs::write(
            modules.join(".package-lock.json"),
            r#"{"lockfileVersion":3,"packages":{"node_modules/p":{"version":"1.0.0"}}}"#,
        )
        .unwrap();
    }
    // The new runtime lookup by x must precede the manifest readers.
    let (name, prefix) = match install {
        Install::Manifest => ("y", "import pkg from 'p/package.json' with {type:'json'}; "),
        Install::Npm | Install::Dangling => ("", "import 'p'; "),
        _ => ("", ""),
    };
    let sibling = |i| format!("{name}{i}.test.mjs");
    for i in 0..7 {
        fs::write(repo.root.join(sibling(i)), format!("{prefix}{PASS}")).unwrap();
    }
    let fingerprint = || {
        let source = DiskInstall::new(&repo.root).unwrap();
        let value = installed_dependencies(&source, "").unwrap().fingerprint;
        source.finish().unwrap();
        value
    };
    let mut j = repo.start("owner");
    drive(&mut j, |j| {
        j.engine().control().ready && j.engine().status().files.iter().all(|f| f.current)
    });
    let durable = || -> (i64, Option<String>, i64) {
        repo.read(|tx| {
            tx.query_row(
                "SELECT count(key), max(CASE WHEN path=? THEN key END),
                 (SELECT count(*) FROM known_states s JOIN checks c ON c.id=s.check_id
                  WHERE validity='current' AND c.kind='file') FROM test_file_keys",
                [sibling(1)],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
        })
    };
    let (keys, old, current) = durable();
    assert_eq!((keys, current), (8, 8));
    let published = fingerprint();
    if let Some(after) = after {
        fs::write(path, after).unwrap();
    } else {
        fs::rename(modules.join(".real"), modules.join(".gone")).unwrap();
    }
    let edit = if matches!(install, Install::Manifest) {
        format!("import 'p'; {PASS}")
    } else {
        format!("{PASS}\n// edit")
    };
    fs::write(repo.root.join("x.test.mjs"), edit).unwrap();
    assert_eq!(
        published == fingerprint(),
        !matches!(install, Install::Patch)
    );
    if confirm {
        assert!(!j.engine_mut().confirm_inputs(1000).unwrap());
    } else {
        j.engine_mut().reconcile();
        j.engine_mut().step(1, 1000).unwrap();
    }
    let subset = j.engine().pending_withdrawal();
    assert!(commit(&mut j).is_empty());
    assert_eq!(durable(), (0, None, 0), "subset: {subset:?}");
    assert!(subset.is_none());

    if break_discovery {
        // Discovery cannot repair a stale Revision if the next config read fails.
        let config = repo.root.join("squeal.config.json");
        let good = fs::read(&config).unwrap();
        unreadable(&config);
        j.engine_mut().step(1, 1000).unwrap();
        assert!(j.engine().control().problem.is_some());
        assert_eq!(durable(), (0, None, 0));
        j.retire().unwrap();
        assert_eq!(durable(), (0, None, 0));
        fs::remove_dir(&config).unwrap();
        fs::write(config, good).unwrap();
        j = repo.start("retry");
    }
    drive(&mut j, |j| {
        matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
    });
    repo.rollback(&mut j);
    assert_eq!(durable(), (0, None, 0));
    assert!(commit(&mut j).is_empty());
    let (keys, new, current) = durable();
    assert_eq!(keys, 8);
    if matches!(install, Install::Dangling) {
        // Missing and opaque scans key alike, but only a successful scan is proof.
        assert_eq!(old, new);
        assert_eq!(current, 7);
    } else {
        assert_eq!(current, 0);
        assert_ne!(old, new);
    }
    let keys = |j: &squeal_daemon::journal::Journal| {
        j.engine()
            .status()
            .files
            .into_iter()
            .map(|f| (f.file.path, f.key))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let retried = keys(&j);
    assert_eq!(retried.get(&sibling(1)), new.as_ref());
    j.retire().unwrap();
    let mut cold = repo.start("cold");
    ready(&mut cold);
    assert_eq!(retried, keys(&cold));
    cold.retire().unwrap();
}
