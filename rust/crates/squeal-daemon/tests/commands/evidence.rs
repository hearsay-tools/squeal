use super::*;
use rusqlite::{Connection, Result, Transaction};
use squeal_daemon::{
    commands::{Row, View},
    consumers::{self, Facts, Key, Pin, Slot},
    launch::ServerGuard,
    ledger, results,
    writer::{self, Completion, Job, Priority, Writers},
};
use squeal_engine::outcomes;
use squeal_hooks::{Origin, before::Outcome};
use squeal_scheduler::Phase;
use squeal_store::StoreKind::Main;
use squeal_text::check::CheckId;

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
            "INSERT INTO test_file_keys VALUES (?, 'p', 'x.js','K',2,NULL)",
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
    let selection = source.select(&files, None, end()).unwrap();
    let policy = squeal_policy::load_policy(root);
    let checks = [
        (
            CheckId::File {
                project: "p".into(),
                test_path: "x.js".into(),
            },
            Outcome::Pass,
        ),
        (
            CheckId::Test {
                project: "p".into(),
                test_path: "x.js".into(),
                full_name: "case".into(),
            },
            Outcome::Fail,
        ),
    ];
    let rows = [Row {
        file: &files[0],
        key: Some("K"),
        current: true,
        phase: Some(Phase::Settled),
        run_id: Some("run"),
        checks: &checks,
    }];
    let view = View {
        root,
        registration: "reg",
        revision: 2,
        policy: &policy.policy,
        growth: Some(0),
        fresh: true,
        listed: true,
        complete: true,
        refined: true,
        installed: true,
        omitted: None,
        rows: &rows,
    };
    macro_rules! prepare {
        ($v:expr) => {
            writer::snapshot(&scratch, Main, |tx| selection.prepare(tx, &pin, $v)).unwrap()
        };
    }
    let prepared = prepare!(&view).unwrap();
    for v in [
        View {
            refined: false,
            ..view
        },
        View {
            fresh: false,
            ..view
        },
        View {
            complete: false,
            ..view
        },
        View {
            installed: false,
            ..view
        },
        View {
            listed: false,
            ..view
        },
        View {
            growth: Some(1),
            ..view
        },
        View {
            growth: None,
            ..view
        },
        View {
            revision: 3,
            ..view
        },
    ] {
        assert!(prepare!(&v).is_none());
    }
    for row in [
        Row {
            current: false,
            ..rows[0]
        },
        Row {
            checks: &checks[..1],
            ..rows[0]
        },
        Row {
            phase: Some(Phase::Queued),
            ..rows[0]
        },
        Row {
            run_id: Some("old"),
            ..rows[0]
        },
    ] {
        let v = View {
            rows: &[row],
            ..view
        };
        assert!(prepare!(&v).is_none());
    }
    let mut wrong = checks.clone();
    wrong[1].1 = Outcome::Pass;
    let mismatch = View {
        rows: &[Row {
            checks: &wrong,
            ..rows[0]
        }],
        ..view
    };
    assert!(prepare!(&mismatch).unwrap().confirm(&mismatch).is_none());
    assert!(
        prepare!(&view)
            .unwrap()
            .confirm(&View {
                registration: "other",
                ..view
            })
            .is_none()
    );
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
            "UPDATE test_file_keys SET pending='queued'",
            "UPDATE test_file_keys SET pending=NULL",
        ),
        (
            "UPDATE known_states SET validity='stale' WHERE outcome='fail'",
            "UPDATE known_states SET validity='current'",
        ),
        (
            "UPDATE known_states SET outcome='pass' WHERE outcome='fail'",
            "UPDATE known_states SET outcome='fail' WHERE check_id IN (SELECT id FROM checks WHERE kind='test')",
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
        tx.execute("UPDATE test_file_keys SET key=NULL", [])
    });
    assert!(!write(&writers, wt, move |tx| guard.check(tx)));
    assert!(prepare!(&view).is_none());
    writer::snapshot(&scratch, Main, |tx| {
        assert!(pin.read(tx, Slot::TestCommandDenied)?.stored().is_none());
        Ok(())
    })
    .unwrap();
    write(&writers, wt, |tx| {
        tx.execute("UPDATE test_file_keys SET key='K'", [])?;
        tx.execute(
            "UPDATE meta SET value=hex(zeroblob(524288)) WHERE key LIKE 'dev.results.%'",
            [],
        )
    });
    assert!(writer::snapshot(&scratch, Main, |tx| selection.prepare(tx, &pin, &view)).is_err());
    writers.close().unwrap();
}
