use rusqlite::{Result, Transaction};
use squeal_daemon::consumers::*;
use squeal_daemon::launch::ServerGuard;
use squeal_daemon::scratch::Scratch;
use squeal_daemon::writer::{Completion, Job, Priority, Writers};
use squeal_hooks::Origin;
use squeal_store::StoreKind;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use crate::common::git;

fn fixture() -> (tempfile::TempDir, Scratch, ServerGuard) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    let guard = ServerGuard::acquire(&scratch).unwrap();
    (tmp, scratch, guard)
}

fn write<T: Send + 'static>(
    writers: &Writers,
    f: impl Fn(&Transaction<'_>) -> Result<T> + Send + 'static,
) -> T {
    let job = Job::new("root", Priority::Edit, f);
    let mut ticket = writers.writer(StoreKind::Main).submit(job).unwrap();
    let start = Instant::now();
    loop {
        match ticket.poll() {
            Some(Completion::Committed(value)) => return value,
            Some(Completion::RolledBack { error, .. } | Completion::Ambiguous(error)) => {
                panic!("{error}")
            }
            None => {
                assert!(start.elapsed() < Duration::from_secs(5));
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

use squeal_daemon::test_news;
use squeal_hooks::news;

fn register(tx: &Transaction<'_>, session: &str) -> Result<Pin> {
    Ok(open(
        tx,
        &Key::new("root", session, "main")?,
        &Origin::Register,
        &Facts::new(1, squeal_hooks::Harness::OpenCode),
    )?
    .consumer)
}

fn pass(tx: &Transaction<'_>, id: i64) -> Result<()> {
    tx.execute(
        "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
                VALUES(?1,'test','app','x',?1,0,1)",
        [id],
    )?;
    tx.execute(
        "INSERT INTO main.known_states(worktree_id,check_id,outcome,validity)
                VALUES('root',?1,'pass','stale')",
        [id],
    )?;
    Ok(())
}

#[test]
fn accepted_silent_pass_advances_only_the_captured_mark() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    let (c, held) = write(&writers, |tx| {
        let c = register(tx, "a")?;
        pass(tx, 1)?;
        let read = test_news::read(tx, &c, 2, None)?;
        let roots = news::TempRoots::new(&["/tmp"]);
        let plan = news::plan(&read.snapshot(&roots), None);
        assert!(plan.entries.is_empty());
        assert!(plan.patch.advance.is_some());
        let patch = plan.patch;
        Ok((c, read.prepare(patch)?))
    });
    write(&writers, move |tx| {
        pass(tx, 2)?;
        assert!(!held.guard.revalidate(tx)?);
        assert!(
            held.view
                .commit_complete(tx, &held.updates, &[], held.advance.unwrap())?
        );
        let view = c.view(tx)?;
        assert!(view.stored().is_empty());
        assert_eq!(view.told(1).unwrap().told_at, 2);
        assert_eq!(view.told(2), None);
        Ok(())
    });
    writers.close().unwrap();
}

mod results;
mod shared;

#[test]
fn inherited_baseline_reads_registration_key_closure_frame_and_history() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, |tx| {
        tx.execute_batch(r#"INSERT INTO revisions VALUES ('root',1,10,'old',0,'start','[]');
        INSERT INTO main.test_file_keys VALUES ('root','app','x','A',1,NULL);
        INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES ('peer','/peer','/git',0,1);
        INSERT INTO meta VALUES('runners:root','[{"project":"app","runner":"vitest"}]');
        INSERT INTO file_hashes VALUES('root','app/node_modules/.pnpm/lock.yaml',0,0,1,1,'h');"#)?;
        let c = register(tx, "a")?;
        pass(tx, 1)?;
        tx.execute_batch(r#"INSERT INTO revisions VALUES ('root',2,20,NULL,1,'watch','[{"path":"src"}]');
        UPDATE main.test_file_keys SET key='K';
        INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at)
            VALUES(1,'A','pass',1,'peer',1,0,'prior',1,1);
        INSERT INTO test_files VALUES('app','x','["src","x"]',1,'static',1,'root');
        INSERT INTO failure_texts VALUES('id',NULL,'[{"loadAverage":3.25,"location":{"path":"src","line":1,"column":2},"stack":"at src:1:2\nat x:3:4"}]');
        INSERT INTO results(check_id,key,outcome,duration_ms,fingerprint,failure_id,worktree_id,revision,dirty,run_id,recorded_at,last_used_at)
            VALUES(1,'K','fail',1,'B','id','peer',2,0,'later',2,2);
        UPDATE main.known_states SET outcome='fail',origin_kind='inherited',origin_worktree='peer',origin_commit='commit',
            fingerprint='B',summary='timed out in 10ms',location_path='src',location_line=1,location_column=2;
        INSERT INTO meta VALUES('failure-keys:root','{"test\u0000app\u0000x\u00001":"K"}');
        INSERT INTO meta VALUES('state.baseline-findings.root','{"checkpointId":"id","entries":["test\u0000app\u0000x\u00001\u0000B"]}');"#)?;
        crate::prove::prove_by(tx, "root", "peer")?;
        tx.execute("UPDATE results SET run_id='proof' WHERE key='K'", [])?;
        let read = test_news::read(tx, &c, 3, None)?;
        let roots = news::TempRoots::new(&["/tmp"]);
        let p = news::plan(&read.snapshot(&roots), None);
        let e = &p.entries[0];
        assert!(e.baseline);
        assert!(matches!(e.facts.before, Some(news::BeforeEdits::Passed)));
        assert_eq!(e.facts.load, Some(3.25));
        assert_eq!(e.facts.frame.unwrap().line, 3.);
        assert_eq!(e.facts.touched.as_ref().unwrap(), &["src"]);
        assert_eq!(p.dependencies_installed(read.installed), Some(true));
        assert!(
            matches!(&e.state.unwrap().evidence.origin,news::Origin::Inherited{root:Some(r),..} if r=="/peer")
        );
        tx.execute_batch("INSERT INTO transitions VALUES(1,'root',1,'to-unknown','pass','unknown',NULL,NULL,1,1),
            (2,'root',1,'first-seen-fail','unknown','fail',NULL,'A',1,1),
            (3,'root',1,'fail-changed','fail','fail','A','B',1,1);")?;
        assert!(!read.guard().revalidate(tx)?);
        let read = test_news::read(tx, &c, 4, None)?;
        let p = news::plan(&read.snapshot(&roots), None);
        assert_eq!(p.entries[0].kind, news::Kind::PassToFail);
        Ok(())
    });
    writers.close().unwrap();
}

/// A read costs the same whatever a told failure went through before.
#[test]
fn the_old_steps_of_a_told_failure_are_not_read() {
    use std::sync::{Arc, atomic::*};
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    let c = write(&writers, |tx| {
        pass(tx, 1)?;
        tx.execute(
            "UPDATE main.known_states SET outcome='fail',fingerprint='F'",
            [],
        )?;
        register(tx, "s")
    });
    let mut db = rusqlite::Connection::open(scratch.database(StoreKind::Main).unwrap()).unwrap();
    let mut read = |n: i64, at: i64| {
        db.execute(
            "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<?1)
            INSERT INTO transitions(worktree_id,check_id,kind,from_outcome,to_outcome,to_fingerprint,revision,at)
            SELECT 'root',1,'pass-to-fail','pass','fail','F',1,?2 FROM n",
            [n, at],
        )
        .unwrap();
        let steps = Arc::new(AtomicU64::new(0));
        let count = steps.clone();
        let step = move || count.fetch_add(1, Ordering::Relaxed) == u64::MAX;
        db.progress_handler(1, Some(step)).unwrap();
        let tx = db.transaction().unwrap();
        let read = test_news::read(&tx, &c, 3, None).unwrap();
        drop(tx);
        db.progress_handler(0, None::<fn() -> bool>).unwrap();
        let roots = news::TempRoots::new(&["/tmp"]);
        let plan = news::plan(&read.snapshot(&roots), None);
        let kinds: Vec<_> = plan.entries.iter().map(|e| e.kind).collect();
        (steps.load(Ordering::Relaxed), kinds)
    };
    // Told when it was registered, at 1.
    let one = read(1, 1);
    assert_eq!(one.1, []);
    assert_eq!(read(5000, 1), one);
    assert_eq!(read(1, 2).1, [news::Kind::PassToFail]);
    writers.close().unwrap();
}

#[test]
fn overflow_and_missing_identity_never_retire_a_failure() {
    let (_tmp, scratch, _guard) = fixture();
    let w = Writers::open(&scratch).unwrap();
    write(&w, |tx| {
        pass(tx, 1)?;
        tx.execute(
            "UPDATE main.known_states SET outcome='fail',fingerprint='F'",
            [],
        )?;
        let c = register(tx, "s")?;
        tx.execute("DELETE FROM main.known_states", [])?;
        tx.execute_batch(
            "WITH RECURSIVE n(i) AS (VALUES(0) UNION ALL SELECT i+1 FROM n WHERE i<32768)
            INSERT INTO main.test_file_keys SELECT 'root','p',cast(i AS TEXT),NULL,1,NULL FROM n;",
        )?;
        assert!(test_news::read(tx, &c, 2, None).is_err());
        tx.execute("DELETE FROM main.test_file_keys WHERE path='32768'", [])?;
        assert!(test_news::read(tx, &c, 2, None).is_ok());
        tx.execute(
            "INSERT INTO meta VALUES('retries',printf('%*s',134217729,'[]'))",
            [],
        )?;
        assert!(test_news::read(tx, &c, 2, None).is_err());
        tx.execute("DELETE FROM meta WHERE key='retries'", [])?;
        tx.execute("DELETE FROM checks WHERE id=1", [])?;
        assert!(test_news::read(tx, &c, 2, None).is_err());
        assert_eq!(
            c.view(tx)?.told(1).unwrap().fingerprint.as_deref(),
            Some("F")
        );
        Ok(())
    });
    w.close().unwrap();
}

#[test]
fn registration_excludes_parked_edits_and_distinguishes_start_scans() {
    let (_tmp, scratch, _guard) = fixture();
    let w = Writers::open(&scratch).unwrap();
    write(&w, |tx| {
        tx.execute_batch(r#"INSERT INTO revisions VALUES ('root',1,10,NULL,0,'start','[{"path":"initial"}]');
        INSERT INTO worktrees(id,root,common_dir,is_main,registered_at,daemon_started_at) VALUES ('root','/root','/git',1,1,7);"#)?;
        let c = register(tx, "a")?;
        let roots = news::TempRoots::new(&["/tmp"]);
        let first = test_news::read(tx, &c, 1, None)?;
        assert_eq!(first.snapshot(&roots).changes.unwrap().unknown.len(), 1);
        assert!(c.end(tx, 1)?);
        tx.execute_batch(
            r#"INSERT INTO revisions VALUES ('root',2,20,NULL,1,'watch','[{"path":"parked"}]');"#,
        )?;
        let c = register(tx, "a")?;
        assert!(!first.guard().revalidate(tx)?);
        let mut facts = Facts::new(1, squeal_hooks::Harness::OpenCode);
        facts.scanned = Some(7);
        let scanned = open(
            tx,
            &Key::new("root", "b", "main")?,
            &Origin::Register,
            &facts,
        )?
        .consumer;
        tx.execute_batch(
            r#"INSERT INTO revisions VALUES ('root',3,30,NULL,1,'start','[{"path":"maybe"}]'),
        ('root',4,40,NULL,1,'watch','[{"path":"seen"}]');"#,
        )?;
        let read = test_news::read(tx, &c, 2, None)?;
        let changes = read.snapshot(&roots).changes.unwrap();
        assert_eq!(changes.changed, ["seen".into()].into());
        assert_eq!(changes.unknown, ["initial".into(), "maybe".into()].into());
        assert!(!changes.sees_every_change);
        let read = test_news::read(tx, &scanned, 2, None)?;
        let changes = read.snapshot(&roots).changes.unwrap();
        assert!(changes.sees_every_change);
        assert_eq!(changes.unknown, ["maybe".into()].into());
        tx.execute("UPDATE worktrees SET daemon_started_at=8", [])?;
        assert!(!read.guard().revalidate(tx)?);
        tx.execute("UPDATE meta SET value=json_replace(value, '$.\"a\\nmain\".gaps',json('[[3,2]]')) WHERE key='revision-registered:root'", [])?;
        assert!(test_news::read(tx, &c, 2, None).is_err());
        Ok(())
    });
    w.close().unwrap();
}

use crate::evidence::snapshot_data;
