use super::*;
use consumers::{Key, Opened, Slot};
use daemon::{
    hook_presence::{Ensure, History},
    hook_read::{FirstDecision, FirstRequest, FirstStop},
    hook_registration::before_engine,
    launch::ServerGuard,
    lifecycle::Seed,
};
use rusqlite::{Error, Result as Sql, Transaction};
use squeal_json::JsString;

fn first<'a>(key: &'a Key, command: &'a JsString) -> FirstRequest<'a> {
    FirstRequest {
        key,
        harness: Harness::ClaudeCode,
        command,
        process: None,
        at: 200,
        end: end(),
    }
}

fn key(repo: &Repo, session: &str) -> Key {
    Key::new(
        &squeal_keys::files::worktree_id(repo.root.to_str().unwrap()),
        session,
        "main",
    )
    .unwrap()
}

fn open(
    tx: &Transaction<'_>,
    key: &Key,
    stop: &FirstStop,
) -> Sql<(Opened, daemon::hook_read::FirstSeed)> {
    let (facts, data) = stop.read(tx, key)?;
    let opened = register(tx, key, facts)?;
    stop.save(tx, &opened, &data)?;
    Ok((opened, data))
}

fn register(tx: &Transaction<'_>, key: &Key, facts: consumers::Facts) -> Sql<Opened> {
    Ok(Opened {
        consumer: consumers::open_at_stop(tx, key, &facts)?.ok_or(Error::InvalidQuery)?,
        kept: false,
        removed: vec![],
    })
}

fn rejected(
    repo: &Repo,
    key: &Key,
    check: impl Fn(&Transaction<'_>, &Key) -> Sql<()> + Send + 'static,
) {
    rejected_as(&Error::InvalidQuery.to_string(), repo, key, check);
}

/// `why` is the refusal's text: a first Stop reads again only when it moved.
fn rejected_as(
    why: &str,
    repo: &Repo,
    key: &Key,
    check: impl Fn(&Transaction<'_>, &Key) -> Sql<()> + Send + 'static,
) {
    let owned = key.clone();
    let mut ticket = repo
        .writer
        .submit(Job::new(
            key.identity().worktree_id.clone(),
            Priority::Edit,
            move |tx| check(tx, &owned),
        ))
        .unwrap();
    wait(|| match ticket.poll() {
        None => false,
        Some(Completion::RolledBack { error, .. }) => {
            assert_eq!(error.to_string(), why);
            true
        }
        _ => panic!("expected a known rollback"),
    });
    repo.read(|tx| {
        assert!(key.resolve(tx)?.is_none());
        assert!(key.absence(tx)?.is_some());
        assert_eq!(
            tx.query_row(
                "SELECT count(*) FROM consumer_views WHERE session_id=?",
                [&key.identity().session_id],
                |r| r.get::<_, i64>(0)
            )?,
            0
        );
        Ok(())
    });
}

fn project(
    repo: &Repo,
    key: &Key,
    stop: FirstStop,
    verify: impl Fn(FirstDecision<'_>) + Send + 'static,
) -> (Pin, String) {
    let k = key.clone();
    write(repo, move |tx, _| {
        let (opened, data) = open(tx, &k, &stop)?;
        let json = stop.decide(tx, &opened, &data, |d| {
            assert!(d.facts.guard.revalidate(tx, d.external)?);
            assert_eq!(d.display.command.as_str(), Some("sq"));
            assert_eq!(d.registration.at(), 200);
            assert!(d.registration.recorded().unwrap().witnessed());
            let view = d.facts.view(None);
            assert_eq!((view.turn, view.holds, view.idle), (0, 0, false));
            assert_eq!(view.endpoint, d.facts.fresh);
            assert!(
                opened
                    .consumer
                    .read(tx, Slot::RegistrationOwed)?
                    .stored()
                    .is_none()
            );
            let json = squeal_json::to_string(&d.status.raw);
            verify(d);
            Ok(json)
        })?;
        Ok((opened.consumer, json))
    })
}

#[test]
fn recorded_uses_the_resumed_bound_and_same_header_as_the_committed_reader() {
    let repo = Repo::new();
    let guard = ServerGuard::acquire(&repo.scratch).unwrap();
    let root = repo.root.to_str().unwrap().to_owned();
    write(&repo, move |tx, id| {
        daemon::ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
        let key = Key::new(id, "s", "main")?;
        let mut start = consumers::Facts::new(1, Harness::ClaudeCode);
        start.head = Some("old".into());
        let pin = consumers::open_at_stop(tx, &key, &start)?.unwrap();
        tx.execute(
            "INSERT INTO revisions VALUES(?,1,5,NULL,0,'start','[]')",
            [id],
        )?;
        assert!(pin.end(tx, 6)?);
        tx.execute(
            "INSERT INTO revisions VALUES(?,2,10,NULL,0,'watch','[]')",
            [id],
        )
    });
    let key = key(&repo, "s");
    let command = "sq".into();
    let req = first(&key, &command);
    before_engine(&repo.scratch, &settings(&repo.root), |env| {
        let history = History::private(&repo.scratch, env.root(), &guard, 200, end()).unwrap();
        let plan = req
            .recorded_stop(&repo.scratch, env, &history, Ensure::Skipped)
            .unwrap();
        assert_ne!(plan.external().head().unwrap(), "old");
        let stop = plan
            .recheck(201, || panic!("history sampled live presence"))
            .unwrap();
        let (pin, json) = project(&repo, &key, stop, |d| {
            assert!(!d.facts.fresh && d.facts.recorded.is_some() && d.confirmed.is_none());
            let view = d.facts.view(None);
            assert_eq!(view.edits.registered_head, Some("old"));
            assert_eq!(view.edits.since, Some(0));
            assert_eq!(view.revision, 2);
            let bound = d.facts.code_bound().unwrap();
            assert_eq!(bound.since, 1.);
            assert_eq!(bound.gaps, [(1., 2.)]);
        });
        let read = Request {
            turn: 0,
            endpoint: false,
            ..request(&pin, &command)
        };
        read.observe(
            &repo.scratch,
            Mode::RecordedStop(env),
            history.after(201, Ensure::Skipped, false).unwrap(),
            Plan::Facts,
            |s| {
                assert_eq!(squeal_json::to_string(&s.status.raw), json);
                let f = s.facts.as_ref().unwrap();
                assert_eq!(f.code_bound().unwrap().gaps, [(1., 2.)]);
                assert_eq!(f.view(None).edits.registered_head, Some("old"));
                s.recheck()
            },
        )
        .unwrap();
        Ok(())
    })
    .unwrap();
}

#[test]
fn recorded_rejects_moved_history_and_another_capture_even_in_the_same_ms() {
    let repo = Repo::new();
    let guard = ServerGuard::acquire(&repo.scratch).unwrap();
    let key = key(&repo, "s");
    let command = "sq".into();
    let req = first(&key, &command);
    before_engine(&repo.scratch, &settings(&repo.root), |env| {
        let history = History::private(&repo.scratch, env.root(), &guard, 200, end()).unwrap();
        let plan = || {
            req.recorded_stop(&repo.scratch, env, &history, Ensure::Skipped)
                .unwrap()
        };
        let ready = || plan().recheck(200, || unreachable!()).unwrap();
        let original = ready();
        rejected(&repo, &key, move |tx, k| {
            let (mut facts, data) = original.read(tx, k)?;
            facts.at += 1;
            let opened = register(tx, k, facts)?;
            original.save(tx, &opened, &data)
        });
        let a = ready();
        let b = ready();
        rejected(&repo, &key, move |tx, k| {
            let (opened, data) = open(tx, k, &a)?;
            b.decide(tx, &opened, &data, |_| panic!("substituted another plan"))
        });
        let p = plan();
        let a = ready();
        write(&repo, |tx, id| {
            tx.execute(
                "INSERT INTO meta VALUES('daemon-stopped:'||?,?)",
                (id, r#"{"at":200,"tree":null,"untilStart":true}"#),
            )
        });
        assert!(p.recheck(200, || unreachable!()).is_err());
        rejected(&repo, &key, move |tx, k| a.read(tx, k).map(drop));
        Ok(())
    })
    .unwrap();
}

#[path = "first/live.rs"]
mod fresh;
