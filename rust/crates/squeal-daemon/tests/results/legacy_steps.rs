//! 032-714: the copy of the stable release's proofs, a few files in each job.
use super::{count, fixture::*, legacy::legacy, text};
use crate::engine::{Repo, end};
use rusqlite::Connection;
use squeal_daemon::{
    consumers::{self, Facts, Key},
    journal::Journal,
    test_news,
    writer::{Completion, Job, Priority, snapshot},
};
use squeal_hooks::{
    Harness, Origin,
    news::{self, Validity},
};
use squeal_store::StoreKind;

const NOTE: &str = "SELECT count(*) FROM meta WHERE key LIKE 'dev.ledger.%.copying'";
const PROOFS: &str = "SELECT count(*) FROM meta WHERE key LIKE 'dev.results.%'";

/// `legacy`, whose x.js has a failure, with passing files before it in order.
fn many(files: usize) -> (Repo, String) {
    let (repo, wt) = legacy();
    let db = repo.fault_db();
    db.execute_batch(&format!(
        r#"CREATE TEMP TABLE n AS WITH RECURSIVE i(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM i WHERE n<{files})
               SELECT n, printf('f%03d.js',n) AS path FROM i;
           INSERT INTO main.test_file_keys SELECT k.worktree_id,k.project,n.path,k.key,k.revision,NULL FROM test_file_keys k, n;
           INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
               SELECT c.id+1000*n.n,c.kind,c.project,n.path,c.full_name,c.templated,c.first_seen_at
               FROM checks c, n WHERE c.id<1000 AND (c.kind='file' OR c.full_name='green');
           INSERT INTO results SELECT r.check_id+1000*n.n,r.key,'pass',r.duration_ms,r.location_path,
               r.location_line,r.location_column,NULL,NULL,r.worktree_id,r.revision,r.commit_sha,r.dirty,r.run_id,
               r.recorded_at,r.last_used_at
               FROM results r JOIN checks c ON c.id=r.check_id, n WHERE c.kind='file' OR c.full_name='green';
           INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,observed_at,commit_sha,origin_kind,
               duration_ms,location_path,location_line,location_column)
               SELECT s.worktree_id,s.check_id+1000*n.n,'pass',s.validity,s.observed_at,s.commit_sha,s.origin_kind,
               s.duration_ms,s.location_path,s.location_line,s.location_column
               FROM known_states s JOIN checks c ON c.id=s.check_id, n WHERE c.id<1000 AND (c.kind='file' OR c.full_name='green');
           UPDATE runs SET test_files=(SELECT json_group_array(json_object('project',project,'path',path)) FROM test_file_keys);"#
    ))
    .unwrap();
    (repo, wt)
}

fn proofs(db: &Connection) -> Vec<(String, String)> {
    db.prepare("SELECT key,value FROM meta WHERE key LIKE 'dev.results.%' ORDER BY key")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn on_writer(repo: &Repo, sql: String) {
    let job = Job::new("fault", Priority::Edit, move |tx| tx.execute_batch(&sql));
    match repo.writer.submit(job).unwrap().wait_until(end()) {
        Completion::Committed(()) => (),
        Completion::RolledBack { error, .. } | Completion::Ambiguous(error) => panic!("{error}"),
    }
}

/// Starts, and dies in the job that would copy `path`: that job is undone.
fn killed(repo: &Repo, path: &str, incarnation: &str) {
    on_writer(
        repo,
        format!(
            r#"CREATE TEMP TRIGGER cut BEFORE INSERT ON main.meta WHEN NEW.key LIKE 'dev.results.%"{path}"]'
               BEGIN SELECT RAISE(ABORT,'cut'); END"#
        ),
    );
    let reg = repo.registration(&repo.root, incarnation);
    let error = Journal::start(&repo.scratch, &repo.writer, reg, 0, 100).err();
    let error = error.unwrap().to_string();
    assert!(error.contains("cut"), "{error}");
    on_writer(repo, "DROP TRIGGER IF EXISTS temp.cut".into());
}

#[test]
fn a_kill_at_each_step_ends_with_the_proofs_of_one_uncut_copy() {
    let (repo, _) = many(20);
    repo.start("whole").retire().unwrap();
    let db = repo.fault_db();
    let whole = proofs(&db);
    assert_eq!((whole.len(), count(&db, NOTE)), (21, 0));
    for (path, copied) in [("f001.js", 0), ("f008.js", 0), ("f009.js", 8), ("x.js", 16)] {
        let (repo, _) = many(20);
        let db = repo.fault_db();
        killed(&repo, path, "killed");
        assert_eq!(
            (count(&db, PROOFS), count(&db, NOTE)),
            (copied, 1),
            "{path}"
        );
        killed(&repo, "x.js", "again");
        assert_eq!((count(&db, PROOFS), count(&db, NOTE)), (16, 1), "{path}");
        repo.start("last").retire().unwrap();
        let bodies = |rows: Vec<(String, String)>| -> Vec<_> {
            // The name has the worktree's id, and the digest its directory's.
            rows.into_iter()
                .map(|(k, v)| {
                    let file = k.rsplit_once(',').unwrap().1.to_owned();
                    let body = v.split_once(':').unwrap().1.to_owned();
                    let producer = body.rfind("\"producer\"").unwrap();
                    (file, body[..producer].to_owned())
                })
                .collect()
        };
        assert_eq!(bodies(proofs(&db)), bodies(whole.clone()), "{path}");
        assert_eq!(count(&db, NOTE), 0);
    }
}

#[test]
fn a_hooks_write_gets_in_between_two_steps() {
    let (repo, wt) = many(160);
    let writer = repo.writer.clone();
    let seen = std::thread::spawn(move || {
        let mut seen = vec![];
        loop {
            let edit = Job::new("hook", Priority::Edit, |tx| {
                tx.query_row(PROOFS, [], |r| r.get::<_, i64>(0))
            });
            match writer.submit(edit).unwrap().wait_until(end()) {
                Completion::Committed(161) => return seen,
                Completion::Committed(n) => seen.push(n),
                _ => panic!("a write in between failed"),
            }
        }
    });
    let journal = repo.start("busy");
    let mut db = repo.fault_db();
    // Registration returns with the whole copy: no plan ever sees a part.
    assert_eq!(history(&mut db, &wt).len(), 161);
    assert_eq!(count(&db, NOTE), 0);
    let mut seen = seen.join().unwrap();
    seen.dedup();
    assert!(seen.iter().any(|n| (1..161).contains(n)), "{seen:?}");
    assert!(seen.windows(2).all(|n| n[1] - n[0] >= 8), "{seen:?}");
    journal.retire().unwrap();
}

/// What a hook reads for a file whose proof is still owed: the outcome that is
/// recorded, unproved, never as current. It tells nothing and changes no view.
#[test]
fn a_hook_between_two_steps_reads_the_owed_files_as_recorded() {
    let (repo, wt) = many(20);
    let id = wt.clone();
    let open = Job::new(wt.as_str(), Priority::Edit, move |tx| {
        let key = Key::new(&id, "s", "main")?;
        let facts = Facts::new(1, Harness::ClaudeCode);
        Ok(consumers::open(tx, &key, &Origin::Register, &facts)?.consumer)
    });
    let Completion::Committed(pin) = repo.writer.submit(open).unwrap().wait_until(end()) else {
        panic!("not registered")
    };
    let read = || {
        snapshot(&repo.scratch, StoreKind::Main, |tx| {
            let read = test_news::read(tx, &pin, 200, None)?;
            let roots = news::TempRoots::new(&["/tmp"]);
            let now = read.snapshot(&roots);
            let plan = news::plan(&now, None);
            let states: Vec<_> = (now.states.iter())
                .map(|s| (s.check.clone(), s.seen.clone(), s.validity))
                .collect();
            let unproved = now.states.iter().filter(|s| s.evidence.unproved).count();
            Ok((
                states,
                unproved,
                plan.entries.len(),
                plan.patch.writes.len(),
            ))
        })
        .unwrap()
    };
    let before = read();
    assert_eq!(before.1, 44);
    killed(&repo, "x.js", "killed");
    let between = read();
    // x.js with its failure and four more files are owed.
    assert_eq!(between.1, 12);
    repo.start("whole").retire().unwrap();
    let after = read();
    assert_eq!(after.1, 0);
    for r in [&before, &between, &after] {
        assert_eq!(r.0, before.0);
        assert!(r.0.iter().all(|s| s.2 != Validity::Current));
        assert!(r.0.iter().any(|s| s.1.outcome == news::Outcome::Fail));
        assert_eq!((r.2, r.3), (0, 0));
    }
}

#[test]
fn a_newer_proof_between_two_steps_stays_also_of_a_failed_run() {
    for outcome in ["pass", "fail"] {
        let (repo, wt) = many(20);
        let mut db = repo.fault_db();
        killed(&repo, "x.js", "killed");
        db.execute(
            "UPDATE main.test_file_keys SET key='B' WHERE path='x.js'",
            [],
        )
        .unwrap();
        run(&mut db, &wt, "B", "newer", &[("green", outcome)]);
        let newer = proofs(&db).pop().unwrap();
        repo.start("last").retire().unwrap();
        assert_eq!(proofs(&db).pop().unwrap(), newer);
        let known = history(&mut db, &wt);
        assert_eq!((known.len(), count(&db, NOTE)), (21, 0));
        assert_eq!(known[20].1.run.run_id, "newer");
    }
}

/// The stable release runs in the middle of the copy and knows no note.
#[test]
fn after_a_rollback_the_copy_takes_only_what_the_stable_release_has_now() {
    let (repo, wt) = many(20);
    let mut db = repo.fault_db();
    killed(&repo, "f009.js", "killed");
    let own = "SELECT group_concat(key||value) FROM meta WHERE key LIKE 'dev.%'";
    let ours = text(&db, own);
    // x.js ran again, f010.js changed and did not run yet, f011.js failed.
    db.execute_batch("UPDATE main.test_file_keys SET key='B' WHERE path IN ('x.js','f010.js');")
        .unwrap();
    run(&mut db, &wt, "B", "ts2", &[("green", "pass")]);
    db.execute_batch(
        r#"DELETE FROM meta WHERE key LIKE 'dev.results.%"x.js"]';
           UPDATE main.known_states SET outcome='fail' WHERE check_id IN
               (SELECT id FROM checks WHERE test_path='f011.js');"#,
    )
    .unwrap();
    assert_eq!(text(&db, own), ours);
    repo.start("forward").retire().unwrap();
    let known = history(&mut db, &wt);
    let names: Vec<_> = known.iter().map(|(f, _)| f.path.as_str()).collect();
    assert_eq!((names.len(), count(&db, NOTE)), (19, 0));
    assert!(!names.contains(&"f010.js") && !names.contains(&"f011.js"));
    let (file, x) = known.last().unwrap();
    assert_eq!((file.path.as_str(), x.run.run_id.as_str()), ("x.js", "ts2"));
    assert_eq!(x.key.as_deref(), Some("B"));
}

/// A beta without this note copied nothing, ran its engine and left a stamp.
#[test]
fn after_an_older_beta_the_note_copies_nothing_and_goes() {
    let (repo, _) = many(20);
    let db = repo.fault_db();
    killed(&repo, "f009.js", "killed");
    db.execute_batch(
        "INSERT INTO meta SELECT replace(key,'.copying','.stamp'),'other' FROM meta WHERE key LIKE '%.copying'",
    )
    .unwrap();
    repo.start("forward").retire().unwrap();
    assert_eq!((count(&db, PROOFS), count(&db, NOTE)), (8, 0));
}
