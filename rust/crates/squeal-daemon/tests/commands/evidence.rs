use super::*;
use rusqlite::{Connection, Result, Transaction};
use squeal_daemon::{
    consumers::{self, Facts, Key, Pin, Slot},
    launch::ServerGuard,
    ledger,
    registration::evidence::{Evidence, File, Run},
    results,
    writer::{self, Completion, Job, Priority, Writers},
};
use squeal_engine::outcomes;
use squeal_hooks::{Origin, header::Header};
use squeal_scheduler::Phase;
use squeal_store::StoreKind::Main;

fn write<T: Send + 'static>(
    writers: &Writers,
    wt: &str,
    f: impl Fn(&Transaction<'_>) -> Result<T> + Send + 'static,
) -> T {
    let mut ticket = writers
        .writer(Main)
        .submit(Job::new(wt, Priority::Edit, f))
        .unwrap();
    let deadline = end();
    loop {
        match ticket.poll() {
            Some(Completion::Committed(v)) => return v,
            Some(Completion::RolledBack { error, .. } | Completion::Ambiguous(error)) => {
                panic!("{error}")
            }
            None => {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

fn seed(writers: &Writers, root: &Path) -> Pin {
    let root = root.to_str().unwrap().to_owned();
    let wt = squeal_keys::files::worktree_id(&root);
    // Build a real engine completion outside the writer. Only its final publication uses scratch.
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        include_str!("../../../../../test/contracts/store/schema.sql")
            .split_once("-- database: store.sqlite")
            .unwrap()
            .1
            .split("-- database: ")
            .next()
            .unwrap(),
    )
    .unwrap();
    let batch = results_fixture::batch(
        &mut db,
        &wt,
        "K",
        "run",
        outcomes::Completion::Report(&results_fixture::report(&[("case", "fail")])),
    );
    write(writers, &wt, move |tx| {
        let wt = ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
        tx.execute(
            "INSERT INTO revisions VALUES (?,2,10,NULL,0,'watch','[]')",
            [&wt],
        )?;
        tx.execute(
            "INSERT INTO main.test_file_keys VALUES (?, 'p', 'x.js','K',2,NULL)",
            [&wt],
        )?;
        results::apply(tx, &batch)?;
        Ok(consumers::open(
            tx,
            &Key::new(&wt, "s", "main")?,
            &Origin::Start { source: None },
            &Facts::new(1, Harness::ClaudeCode),
        )?
        .consumer)
    })
}

#[test]
fn guarded_current_failure_and_unnumbered_withdrawal() {
    let (tmp, scratch) = fixture();
    let _guard = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let env = env(tmp.path(), None, "en");
    let root = env.root();
    let config = root.join("squeal.config.json");
    let contents =
        r#"{"testCommand":{"denyWhenCurrent":true},"nodeTest":[{"name":"p","include":["*.js"]}]}"#;
    fs::write(&config, contents).unwrap();
    let pin = seed(&writers, root);
    let wt = &pin.key().identity().worktree_id;
    let event = event(".", "node --test x.js");
    let source = Source::read(&env, root, Harness::ClaudeCode, &event).unwrap();
    let files = [TestFileRef {
        project: "p".into(),
        path: "x.js".into(),
    }];
    let selection = source.select(&files, Some(0), &[], end()).unwrap();
    let policy = std::sync::Arc::new(squeal_policy::load_policy(root));
    let known = writer::snapshot(&scratch, Main, |tx| {
        Ok(results::load(tx, wt)?.pop().unwrap().1)
    })
    .unwrap();
    let live = || {
        let mut v = Evidence::new(wt, "reg", policy.clone(), 2);
        v.ready = true;
        v.fresh = true;
        v.growth = Some(0);
        v.omitted = Some(0);
        v.files.push(File {
            project: "p".into(),
            path: "x.js".into(),
            key: "K".into(),
            keyed: true,
            current: true,
            phase: Some(Phase::Settled),
            known: Some(Run::from(&known)),
            ..Default::default()
        });
        v
    };
    let view = live();
    let mut header = Header::decode(&squeal_json::object! {"revision"=>2}, true).unwrap();
    macro_rules! prepare {
        ($v:expr) => {
            writer::snapshot(&scratch, Main, |tx| {
                selection.prepare(tx, &pin, $v, &header)
            })
            .unwrap()
        };
    }
    let prepared = prepare!(&view).unwrap();
    header.listed = false;
    assert!(prepare!(&view).is_none());
    header.listed = true;
    header.awaiting = true;
    assert!(prepare!(&view).is_none());
    header.awaiting = false;
    header.pending = true;
    assert!(prepare!(&view).is_none());
    header.pending = false;
    let changes: &[fn(&mut Evidence)] = &[
        |v| v.refining = true,
        |v| v.fresh = false,
        |v| v.omitted = None,
        |v| v.growth = Some(1),
        |v| v.growth = None,
        |v| v.revision = 3,
        |v| v.worktree = "other".into(),
        |v| v.files[0].current = false,
        |v| {
            v.files[0].known.as_mut().unwrap().checks.pop();
        },
        |v| v.files[0].phase = Some(Phase::Queued),
        |v| v.files[0].known.as_mut().unwrap().run.run_id = "old".into(),
    ];
    for change in changes {
        let mut v = live();
        change(&mut v);
        assert!(prepare!(&v).is_none());
    }
    let mut mismatch = live();
    mismatch.files[0]
        .known
        .as_mut()
        .unwrap()
        .checks
        .iter_mut()
        .find(|c| c.outcome == outcomes::Outcome::Fail)
        .unwrap()
        .outcome = outcomes::Outcome::Pass;
    assert!(prepare!(&mismatch).unwrap().confirm(&mismatch).is_none());
    let mut other = live();
    other.registration = "other".into();
    assert!(prepare!(&view).unwrap().confirm(&other).is_none());
    fs::write(&config, contents.replacen('{', r#"{"bogus":true,"#, 1)).unwrap();
    assert!(prepare!(&view).unwrap().confirm(&view).is_none());
    fs::write(&config, "{}").unwrap();
    assert!(prepare!(&view).unwrap().confirm(&view).is_none());
    fs::write(&config, contents).unwrap();
    let denial = prepared.confirm(&view).unwrap();
    assert!(
        denial
            .reason
            .as_str()
            .unwrap()
            .contains("FAIL  [p] x.js > case")
    );
    assert!(denial.reason.as_str().unwrap().contains("oops"));
    assert_eq!(denial.revision, 2);
    assert!(denial.resume);
    // Independent committed writer jobs before the CAS, no revision movement.
    let guard = denial.guard;
    write(&writers, wt, |tx| {
        tx.execute(
            "INSERT INTO meta SELECT 'dev.ledger.' || id || '.stamp','changed' FROM worktrees",
            [],
        )
    });
    assert!(!writer::snapshot(&scratch, Main, |tx| guard.check(tx)).unwrap());
    write(&writers, wt, |tx| {
        tx.execute("DELETE FROM meta WHERE key LIKE 'dev.ledger.%.stamp'", [])
    });
    for (mutation, restore) in [
        (
            "UPDATE main.test_file_keys SET pending='queued'",
            "UPDATE main.test_file_keys SET pending=NULL",
        ),
        (
            "UPDATE main.known_states SET validity='stale' WHERE outcome='fail'",
            "UPDATE main.known_states SET validity='current'",
        ),
        (
            "UPDATE main.known_states SET outcome='pass' WHERE outcome='fail'",
            "UPDATE main.known_states SET outcome='fail' WHERE check_id IN (SELECT id FROM checks WHERE kind='test')",
        ),
        (
            "INSERT INTO meta VALUES('dev.inventory.growth','1')",
            "DELETE FROM meta WHERE key='dev.inventory.growth'",
        ),
    ] {
        write(&writers, wt, move |tx| tx.execute(mutation, []));
        assert!(prepare!(&view).is_none());
        assert!(!writer::snapshot(&scratch, Main, |tx| guard.check(tx)).unwrap());
        write(&writers, wt, move |tx| tx.execute(restore, []));
        assert!(writer::snapshot(&scratch, Main, |tx| guard.check(tx)).unwrap());
    }
    write(&writers, wt, |tx| {
        tx.execute("UPDATE main.test_file_keys SET key=NULL", [])
    });
    assert!(!write(&writers, wt, move |tx| guard.check(tx)));
    assert!(prepare!(&view).is_none());
    writer::snapshot(&scratch, Main, |tx| {
        assert!(pin.read(tx, Slot::TestCommandDenied)?.stored().is_none());
        Ok(())
    })
    .unwrap();
    write(&writers, wt, |tx| {
        tx.execute("UPDATE main.test_file_keys SET key='K'", [])?;
        tx.execute(
            "UPDATE meta SET value=hex(zeroblob(524288)) WHERE key LIKE 'dev.results.%'",
            [],
        )
    });
    assert!(
        writer::snapshot(&scratch, Main, |tx| selection
            .prepare(tx, &pin, &view, &header))
        .is_err()
    );
    writers.close().unwrap();
}
