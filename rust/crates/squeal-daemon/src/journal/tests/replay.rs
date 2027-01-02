//! 032-1113. Actual journal readers, one Main writer and its commit fence.
use super::*;
use crate::{
    consumers::{self, Facts, Key},
    receipts::{Authority, Route},
    registration::notes,
    settlement::{Action, Bundle, Held},
    writer::Effect,
};
use squeal_hooks::{Harness, Hook, Origin};
use squeal_json::{array, object};

mod proof;

fn peers(n: usize, check: impl FnOnce(&Scratch, &writer::Writers, &Path, &mut [Journal])) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    let root = dir.join("main");
    fs::create_dir(&root).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    crate::common::git(&root, &["init", "-q"]);
    crate::common::git(&root, &["commit", "--allow-empty", "-qm", "base"]);
    let scratch = Scratch::initialize(&root).unwrap();
    let writers = writer::Writers::open(&scratch).unwrap();
    let writer = writers.writer(StoreKind::Main);
    let mut peers = Vec::new();
    inventory::LOADS.set(0);
    for i in 0..n {
        let peer = dir.join(i.to_string());
        crate::common::git(&root, &["worktree", "add", "-qd", peer.to_str().unwrap()]);
        let env = squeal_worktree::WorktreeEnv::new(
            peer,
            dir.clone(),
            dir.clone(),
            "/usr/bin/git".into(),
            Some("/usr/bin/true".into()),
            Default::default(),
        )
        .unwrap();
        let reg = Registration::new(env, "/unused".into(), i.to_string());
        peers.push(Journal::start(&scratch, &writer, reg, 0, 100).unwrap());
    }
    assert_eq!(inventory::LOADS.take(), 1, "one shared seed at this stamp");
    check(&scratch, &writers, &dir.join("0"), &mut peers);
    for peer in peers {
        peer.retire().unwrap();
    }
    writers.close().unwrap();
}

fn publish(name: &'static str, rollback: bool) -> Job<inventory::Growth> {
    let row =
        object! {"testFile"=>object!{"project"=>"app","path"=>"test.js"},"paths"=>array![name]};
    teach(row, rollback)
}

fn teach(row: Value, rollback: bool) -> Job<inventory::Growth> {
    Job::journal("publisher", Priority::Reconcile, move |tx, _| {
        let report = object! {"observed"=>array![row.clone()]};
        let delta = inventory::Delta::new(Some(&report), vec![]).unwrap();
        let (growth, taken, step) = shared::publish(tx, "publisher", &delta, None)?;
        if rollback {
            return Err(rusqlite::Error::InvalidQuery);
        }
        Ok((growth, Effect::Verified.and_taken(taken, step)))
    })
}

/// 032-1332: a run that lists a known folder with all below it, and one that
/// reads many new names, made every worktree read the sets of all test files.
#[test]
fn peers_follow_a_folder_listed_whole_and_a_large_run_without_a_full_read() {
    peers(4, |scratch, writers, _, peers| {
        let writer = writers.writer(StoreKind::Main);
        let folder = |whole: &[&str]| {
            object! {
                "testFile"=>object!{"project"=>"app","path"=>"test.js"},
                "directories"=>array!["src"], "recursive"=>whole.to_vec()
            }
        };
        let many: Vec<_> = (0..4000).map(|i| format!("lib/{i}/index.js")).collect();
        let many = object! {"testFile"=>object!{"project"=>"app","path"=>"b.js"},"paths"=>many};
        for row in [folder(&[]), folder(&["src"]), many] {
            Request::new(teach(row, false)).wait(&writer).unwrap();
            for peer in peers.iter_mut() {
                peer.refresh_shared().unwrap();
            }
        }
        assert_eq!(inventory::LOADS.take(), 0, "full reads by four peers");
        let full = writer::snapshot(scratch, StoreKind::Main, inventory::load).unwrap();
        for peer in peers {
            assert_eq!(peer.replay.steps, 3);
            assert_eq!(peer.stamp, full.stamp);
            let observed = full.observed.as_ref();
            assert!(!peer.engine.merge_shared(observed, &full.globs).unwrap());
        }
    });
}

#[test]
fn peers_follow_one_publication_without_loading_the_union_again() {
    peers(4, |_, writers, _, peers| {
        let writer = writers.writer(StoreKind::Main);
        let growth = Request::new(publish("new.js", false))
            .wait(&writer)
            .unwrap();
        for peer in peers {
            assert!(peer.sync_shared().unwrap());
            assert_eq!(peer.stamp, growth.after);
            assert!(!peer.refresh_shared().unwrap());
        }
        assert_eq!(inventory::LOADS.take(), 0, "full loads by four peers");
    });
}

#[test]
fn ten_peers_follow_the_chain_over_a_turn_remote_notes_and_hook_delivery() {
    peers(10, |scratch, writers, root, peers| {
        let writer = writers.writer(StoreKind::Main);
        let id = peers[0].engine.worktree();
        let book = Authority::<Held, ()>::new(
            Route {
                server: "a".repeat(32),
                registration: "b".repeat(32),
                root: root.to_str().unwrap().into(),
            },
            writers,
        );
        let key = Key::new(id, "one", "main").unwrap();
        let register = Job::new(id, Priority::Edit, move |tx| {
            Ok(consumers::open(
                tx,
                &key,
                &Origin::Start {
                    source: Some("resume".into()),
                },
                &Facts::new(1, Harness::ClaudeCode),
            )?
            .consumer)
        })
        .declared(Effect::no_result);
        let c = Request::new(register).wait(&writer).unwrap();
        let pin = book
            .enroll(Hook {
                harness: Harness::ClaudeCode,
                session: "one".into(),
                agent: "main".into(),
                action: c.generation().clone(),
            })
            .unwrap();
        let end = || Instant::now() + Duration::from_secs(5);
        Request::new(publish("a", false)).wait(&writer).unwrap();
        let active = book
            .immediate(&pin, &c, Action::Prompt, end(), |_| Ok(true))
            .unwrap();
        let note = notes::remote(id, format!("remote-summary:{id}"), "line".into());
        Request::new(note).wait(&writer).unwrap();
        let report = writer::snapshot(scratch, StoreKind::Main, |tx| {
            Bundle::new(&c).heard(tx, true)
        })
        .unwrap();
        let lease = book.reserve(&active, end()).unwrap();
        let vote = book.offer(lease, report).unwrap();
        book.verdict(&active, &vote, true, 5, end())
            .unwrap()
            .unwrap();
        for name in ["a", "b", "c"] {
            Request::new(publish(name, false)).wait(&writer).unwrap();
        }
        for peer in peers {
            assert!(peer.refresh_shared().unwrap());
            assert_eq!(peer.replay.steps, 3);
            assert_eq!(peer.replay.full.len(), 1);
        }
        assert_eq!(inventory::LOADS.take(), 0);
    });
}

#[test]
fn a_foreign_write_breaks_replay_even_without_a_growth_stamp() {
    peers(10, |scratch, writers, _, peers| {
        let writer = writers.writer(StoreKind::Main);
        let db = rusqlite::Connection::open(scratch.database(StoreKind::Main).unwrap()).unwrap();
        Request::new(publish("first", false)).wait(&writer).unwrap();
        db.execute(
            "INSERT INTO meta VALUES('observedStartup.app','[\"setup\"]')",
            [],
        )
        .unwrap();
        Request::new(publish("second", false))
            .wait(&writer)
            .unwrap();
        for peer in peers.iter_mut() {
            assert!(peer.sync_shared().unwrap());
            assert_eq!(peer.replay.steps, 0);
            assert_eq!(peer.replay.full["discontinuity"], 1);
        }
        assert_eq!(inventory::LOADS.take(), 1);
        db.execute(
            "UPDATE meta SET value='[\"setup\",\"other\"]' WHERE key='observedStartup.app'",
            [],
        )
        .unwrap();
        for peer in peers {
            assert!(peer.refresh_shared().unwrap());
            assert_eq!(peer.replay.full["discontinuity"], 2);
        }
        assert_eq!(inventory::LOADS.take(), 1);
    });
}

#[test]
fn rollback_and_unknown_writes_require_a_full_read_before_following_again() {
    peers(1, |_, writers, _, peers| {
        let writer = writers.writer(StoreKind::Main);
        let j = &mut peers[0];
        assert!(
            Request::new(publish("rolled-back", true))
                .wait(&writer)
                .is_err()
        );
        Request::new(publish("committed", false))
            .wait(&writer)
            .unwrap();
        assert!(j.refresh_shared().unwrap());
        assert!(j.engine.ledger().paths().lookup(b"rolled-back").is_none());
        assert!(j.engine.ledger().paths().lookup(b"committed").is_some());
        Request::new(publish("two", false)).wait(&writer).unwrap();
        Request::new(Job::new("unknown", Priority::Ledger, |tx| {
            tx.execute("INSERT INTO meta VALUES('other',1)", [])
        }))
        .wait(&writer)
        .unwrap();
        assert!(j.refresh_shared().unwrap());
        assert_eq!(inventory::LOADS.take(), 2);
        assert_eq!(j.replay.full["discontinuity"], 2);
        Request::new(publish("three", false)).wait(&writer).unwrap();
        assert!(j.refresh_shared().unwrap());
        assert_eq!(j.replay.steps, 1);
    });
}

#[test]
fn import_requires_a_full_read_even_with_a_complete_chain() {
    peers(2, |scratch, writers, _, peers| {
        let writer = writers.writer(StoreKind::Main);
        Request::new(publish("first", false)).wait(&writer).unwrap();
        let db = rusqlite::Connection::open(scratch.database(StoreKind::Main).unwrap()).unwrap();
        db.execute_batch(
            "INSERT INTO imports VALUES('bundle','{}','hash',1);
            INSERT INTO meta VALUES('observedStartup.app','[\"setup\"]');",
        )
        .unwrap();
        for peer in peers {
            assert!(peer.refresh_shared().unwrap());
            assert_eq!(peer.replay.full["import"], 1);
            assert!(peer.engine.ledger().paths().lookup(b"setup").is_some());
        }
        assert_eq!(inventory::LOADS.take(), 1);
    });
}

#[cfg(debug_assertions)]
#[test]
fn the_declared_effect_is_checked_before_commit() {
    peers(1, |_, writers, _, _| {
        let writer = writers.writer(StoreKind::Main);
        let lie = Job::new("bad", Priority::Ledger, |tx| {
            tx.execute("INSERT INTO meta VALUES('observed.app','{}')", [])
        })
        .declared(|| Effect::NoObservations);
        let error = Request::new(lie).wait(&writer).unwrap_err();
        assert!(error.to_string().contains("writer job panicked"), "{error}");
    });
}

#[cfg(debug_assertions)]
#[test]
fn a_replacement_may_revise_only_its_own_withdrawal_without_growth() {
    peers(1, |_, writers, _, _| {
        let writer = writers.writer(StoreKind::Main);
        let put = |root: &'static str| {
            Job::new(root, Priority::Ledger, |tx| {
                tx.execute(
                    "INSERT OR REPLACE INTO meta VALUES('dev.inventory.withdrawn.own','1')",
                    [],
                )
            })
        };
        for lie in [
            put("peer").declared(|| Effect::Verified),
            put("own").declared(|| Effect::NoObservations),
            put("own").declared(|| Effect::Files {
                dirty: vec![],
                inventory: None,
            }),
        ] {
            let error = Request::new(lie).wait(&writer).unwrap_err();
            assert!(error.to_string().contains("writer job panicked"), "{error}");
        }
        Request::new(put("own").declared(|| Effect::Verified))
            .wait(&writer)
            .unwrap();
    });
}

#[test]
fn remote_status_writes_preserve_the_verified_root_but_unknown_metadata_does_not() {
    peers(1, |_, writers, _, _| {
        let writer = writers.writer(StoreKind::Main);
        Request::new(publish("first", false)).wait(&writer).unwrap();
        for prefix in [
            "remote-summary",
            "remote-pool",
            "remote-machine",
            "shared-refused",
            "other",
        ] {
            for value in ["line", ""] {
                let note = notes::remote("publisher", format!("{prefix}:x"), value.into());
                Request::new(note).wait(&writer).unwrap();
                let check = Job::journal("publisher", Priority::Ledger, |_, verified| {
                    Ok((verified, Effect::Unchanged))
                });
                assert_eq!(
                    Request::new(check).wait(&writer).unwrap(),
                    prefix != "other",
                    "{prefix} {value:?}"
                );
            }
        }
    });
}

#[test]
fn a_commit_report_keeps_the_verified_files_of_all_worktrees() {
    peers(1, |_, writers, _, _| {
        let writer = writers.writer(StoreKind::Main);
        Request::new(publish("first", false)).wait(&writer).unwrap();
        for id in ["other", "publisher", "publisher"] {
            let report = notes::commit_report(id, r#"{"seen":"next","reports":[]}"#.into());
            Request::new(report).wait(&writer).unwrap();
            let check = Job::journal("publisher", Priority::Ledger, |_, verified| {
                Ok((verified, Effect::Unchanged))
            });
            assert!(Request::new(check).wait(&writer).unwrap(), "{id}");
        }
    });
}
