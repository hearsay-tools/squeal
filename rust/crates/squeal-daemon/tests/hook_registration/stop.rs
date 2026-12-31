use super::*;
use squeal_daemon::{
    hook_presence::{Ensure, History},
    hook_read::{FirstRequest, FirstSeed, FirstStop},
};
use squeal_json::JsString;

struct Capture {
    revision: f64,
    summary: JsString,
    changes: Option<Vec<JsString>>,
}

fn capture(
    owner: &Owner,
    scratch: &Scratch,
    guard: &ServerGuard,
    env: &WorktreeEnv,
    key: &Key,
) -> Result<(consumers::Opened, Capture), Refusal> {
    let end = end();
    let original = writer::snapshot(scratch, StoreKind::Main, |tx| key.absence(tx))
        .unwrap()
        .ok_or(Refusal::Conflict)?;
    let history = History::private(scratch, env.root(), guard, 16, end).unwrap();
    let plan = FirstRequest {
        key,
        harness: Harness::ClaudeCode,
        command: &"sq".into(),
        process: None,
        at: 16,
        end,
    }
    .recorded_stop(scratch, env, &history, Ensure::Skipped)
    .map_err(|_| Refusal::Invalid)?;
    owner.first_stop(
        env.root(),
        key,
        &original,
        16,
        "sq",
        sides(plan.external().policy())?,
        &mut Offline,
        end,
        |_| {
            let stop = plan.recheck(16, || unreachable!()).unwrap();
            Ok((
                stop,
                |tx: &Transaction<'_>,
                 seed: &FirstStop,
                 opened: &consumers::Opened,
                 data: &FirstSeed,
                 _: &lifecycle::Lines| {
                    seed.decide(tx, opened, data, |decision| {
                        let registration = decision.registration;
                        assert_eq!(registration.known.len(), 1);
                        Ok(Capture {
                            revision: registration.header.tiers.revision,
                            summary: registration.known[0].summary.clone(),
                            changes: registration.known[0].changes.clone(),
                        })
                    })
                },
            ))
        },
    )
}

fn history(w: &Writers, main: &Key) {
    let wt = main.identity().worktree_id.clone();
    write(w, StoreKind::Main, move |tx| {
        tx.execute(
            r#"INSERT INTO revisions VALUES(?,1,13,NULL,0,'watch','[{"path":"import.ts"}]')"#,
            [&wt],
        )?;
        tx.execute(
            "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
             VALUES(1,'test','app','x','test',0,1)",
            [],
        )?;
        tx.execute(
            "INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,summary)
             VALUES(?,1,'fail','stale','first failure')",
            [&wt],
        )?;
        tx.execute(
            r#"INSERT INTO test_files VALUES('app','x','["import.ts","away.ts"]',1,'static',2,?)"#,
            [&wt],
        )?;
        Ok(())
    });
}

// A returning consumer has edits before its gap. The attribution must use
// that restored interval, not a second read after the owner has committed.
#[test]
fn stop_captures_the_restored_closure_before_the_stores_move_without_saving_debt() {
    let (_tmp, s, settings) = fixture();
    let guard = ServerGuard::acquire(&s).unwrap();
    let w = Writers::open(&s).unwrap();
    let owner = Owner::new(&s, &w, context::forget);
    let root = settings.root.to_str().unwrap().to_string();
    write(&w, StoreKind::Main, move |tx| {
        ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
        Ok(())
    });
    let main = key(&settings, "main");
    before_engine(&s, &settings, |env| {
        let reply = handle(
            &owner,
            &mut Offline,
            env.root(),
            &start("startup"),
            12,
            Some(inputs(&s, env)),
            end(),
        )?;
        let LifecycleReply::Opened(g) = reply else {
            panic!("expected registration");
        };
        history(&w, &main);
        let close = Hook {
            action: Lifecycle::EndSession {
                generation: Some(g),
            },
            ..start("startup")
        };
        handle(&owner, &mut Offline, env.root(), &close, 14, None, end())?;
        let wt = main.identity().worktree_id.clone();
        write(&w, StoreKind::Main, move |tx| {
            tx.execute(
                r#"INSERT INTO revisions VALUES(?,2,15,NULL,0,'watch','[{"path":"away.ts"}]')"#,
                [&wt],
            )?;
            Ok(())
        });
        let stop = |k: &Key| capture(&owner, &s, &guard, env, k);
        assert!(matches!(
            stop(&key(&settings, "child")),
            Err(Refusal::Invalid)
        ));
        let (opened, registration) = stop(&main)?;
        assert!(matches!(stop(&main), Err(Refusal::Conflict)));
        write(&w, StoreKind::Main, |tx| {
            tx.execute("UPDATE test_files SET updated_by='different'", [])?;
            tx.execute("DELETE FROM main.known_states", [])?;
            tx.execute(
                "INSERT INTO revisions SELECT worktree_id,3,17,NULL,0,'watch','[]'
                 FROM revisions WHERE number=2",
                [],
            )?;
            Ok(())
        });
        writer::snapshot(&s, StoreKind::Main, |tx| {
            let pin = &opened.consumer;
            assert!(context::owed(tx, pin)?.is_none());
            assert!(lifecycle::lines(tx, pin, "sq")?.code.is_some());
            let records: i64 = tx.query_row(
                "SELECT count(*) FROM meta WHERE key LIKE 'dev.hook-seed:%'",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(records, 0);
            Ok(())
        })
        .unwrap();
        assert_eq!(registration.revision, 2.0);
        assert_eq!(registration.summary, "first failure");
        let changes = registration.changes.as_ref().unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0], "import.ts");
        Ok(())
    })
    .unwrap();
    w.close().unwrap();
}

#[test]
fn oversized_stop_history_rolls_back_the_open() {
    let (_tmp, s, settings) = fixture();
    let guard = ServerGuard::acquire(&s).unwrap();
    let w = Writers::open(&s).unwrap();
    let owner = Owner::new(&s, &w, context::forget);
    let main = key(&settings, "main");
    history(&w, &main);
    write(&w, StoreKind::Main, |tx| {
        tx.execute(
            "UPDATE main.known_states SET summary=?",
            ["x".repeat(1 << 20)],
        )?;
        Ok(())
    });
    let stop = || before_engine(&s, &settings, |env| capture(&owner, &s, &guard, env, &main));
    assert!(matches!(stop(), Err(Refusal::Failed)));
    assert!(
        writer::snapshot(&s, StoreKind::Main, |tx| main.resolve(tx))
            .unwrap()
            .is_none()
    );
    write(&w, StoreKind::Main, |tx| {
        tx.execute("UPDATE main.known_states SET summary='fits'", [])?;
        Ok(())
    });
    assert_eq!(stop().unwrap().1.summary, "fits");
    w.close().unwrap();
}
