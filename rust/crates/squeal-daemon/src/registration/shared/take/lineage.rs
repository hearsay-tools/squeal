//! The import, a concurrent edit and its commit use the same Main writer.
use super::*;
use crate::{
    results,
    writer::{Effect, Writers},
};
use std::os::unix::fs::PermissionsExt;

#[test]
fn import_groups_preserve_other_keys_and_do_not_restore_a_withdrawn_pass() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let writer = writers.writer(StoreKind::Main);
    let run = |job| Request::new(job).wait(&writer).unwrap();
    let inventory = |id| {
        run(Job::journal(id, Priority::Reconcile, |_, _| {
            Ok(((), Effect::Verified))
        }));
    };
    run(Job::new("w", Priority::Ledger, |tx| {
        tx.execute_batch("
        INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES (1,'test','p','x.js','case',0,1);
        INSERT INTO known_states(worktree_id,check_id,outcome,validity) VALUES ('w',1,'pass','current');
        INSERT INTO test_file_keys VALUES ('w','p','x.js','A',1,NULL),('peer','p','x.js','B',1,NULL);")
    }));
    let verified = |id| {
        Request::new(Job::journal(id, Priority::Ledger, |_, yes| {
            Ok((yes, Effect::Unchanged))
        }))
        .wait(&writer)
        .unwrap()
    };
    inventory("w");
    inventory("peer");
    // The second group offers the very key the edit will have withdrawn.
    let mut files = vec![];
    let mut rows = vec![];
    for i in 0..8 {
        let (path, key) = if i == 7 {
            ("x.js".to_owned(), "A".to_owned())
        } else {
            (format!("{i}.js"), format!("k{i}"))
        };
        files.push(object! {
            "project"=>"p", "path"=>path.clone(), "key"=>key.clone(),
            "observed"=>object!{"observed"=>array!["runtime.js"]}
        });
        rows.push(object! {
            "project"=>"p", "testPath"=>path, "kind"=>"file", "key"=>key,
            "outcome"=>"pass", "durationMs"=>1
        });
    }
    let bundle = object! {
        "header"=>object!{"keyFormat"=>KEY_FORMAT_VERSION,"dirty"=>false},
        "testFiles"=>files,"results"=>rows,"observedStartup"=>array![],"environments"=>array![]
    };
    let upload = Arc::new(Upload::new(bundle, "h".into(), "imp".into(), 10).unwrap());
    let lineage = || {
        let job = Job::with_history("peer", Priority::Ledger, |_, before| {
            let origin = before.history.map(|h| h.origin.clone());
            Ok((origin.expect("no other writer"), Effect::Unchanged))
        });
        Request::new(job).wait(&writer).unwrap()
    };
    // The second one has a new name still: the file of the withdrawn pass.
    for known in [false, false, true] {
        let open = upload.clone();
        let db = scratch.database(StoreKind::Main).unwrap();
        let db = rusqlite::Connection::open(db).unwrap();
        let protected = open.protected(&db).unwrap();
        let maps = open.prepare(&db, &protected).unwrap();
        let touches = admission(&open, &maps);
        let before = lineage();
        run(Job::new("shared", Priority::Reconcile, move |tx| {
            assert!(open.begin(tx, &protected, &maps).map_err(sql)?);
            Ok(())
        })
        .declared(touches));
        // Each worktree still follows the lists step by step.
        assert_eq!(Arc::ptr_eq(&before, &lineage()), known);
        assert!(verified("peer"), "begin forgot peer");
        let batch = upload.batches().next().unwrap();
        for (i, (part, _)) in Upload::writes(&batch, HashMap::new()).enumerate() {
            let env = root.clone();
            let group = upload.clone();
            run(Job::new("shared", Priority::Reconcile, move |tx| {
                group
                    .write(tx, &part, &Rekeying::new("w", &env, None), HashMap::new())
                    .map_err(sql)
            })
            .declared(placement));
            assert!(verified("peer"), "group {i} forgot peer");
            if i == 0 {
                run(Job::journal("w", Priority::Ledger, |tx, _| {
                    results::invalidate(tx, "w", None)?;
                    Ok(((), Effect::Worktree))
                }));
                run(Job::new("w", Priority::Ledger, |tx| {
                    tx.execute_batch("INSERT OR REPLACE INTO meta VALUES('head-move.w','new')")
                })
                .declared(Effect::no_result));
            }
        }
        let end = upload.clone();
        run(Job::new("shared", Priority::Reconcile, move |tx| {
            end.finish(tx).map_err(sql)
        })
        .declared(placement));
        assert!(verified("peer"), "finish forgot peer");
        assert!(!verified("w"));
        run(Job::new("check", Priority::Ledger, |tx| {
            assert!(
                tx.prepare("SELECT 1 FROM test_file_keys WHERE worktree_id='w' AND key IS NULL")?
                    .exists([])?
            );
            assert!(
                tx.prepare(
                    "SELECT 1 FROM known_states WHERE worktree_id='w' AND validity='stale'"
                )?
                .exists([])?
            );
            assert_eq!(
                tx.query_row("SELECT count(*) FROM results", [], |r| r.get::<_, i64>(0))?,
                8
            );
            Ok(())
        })
        .declared(|| Effect::Unchanged));
    }
}
