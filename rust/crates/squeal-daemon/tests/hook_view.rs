use squeal_daemon::{self as daemon, hook_read::Owner};
#[path = "registration/fixture.rs"]
#[allow(dead_code)]
mod fixture;
use fixture::*;

#[test]
#[ignore = "requires paired Node executables"]
fn pending_inspection_cannot_claim_current() {
    let repo = Repo::live(BLOCK, true);
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let mut wrong = s.clone();
    wrong.env.insert("X".into(), "one".into());
    assert!(Owner::bind(&repo.scratch, &h, &wrong, h.incarnation()).is_err());
    assert!(Owner::bind(&repo.scratch, &h, &s, "prior").is_err());
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    assert_eq!(owner.environment().temp(), h.temp());
    wait(|| h.temp().join("starts").exists());
    let pending = owner.inspect(end()).unwrap();
    assert!(!pending.fresh && !pending.files[0].current);
    assert!(!h.confirm(&pending, end()).unwrap());
    assert_eq!(pending.files[0].owner.as_deref(), Some("tests"));
    assert!(pending.files[0].tier.is_some());
    assert!(matches!(
        pending.files[0].phase,
        Some(squeal_scheduler::Phase::Running(_))
    ));
    std::fs::write(h.temp().join("go"), "").unwrap();
    h.retire(end()).unwrap();
}

use daemon::{
    consumers::{self, Pin},
    context::Presence,
    writer::{Completion, Job, Priority},
};
use squeal_hooks::{Harness, Origin, header::Rest};
use squeal_presence::DaemonView;

fn write<T: Send + 'static>(
    repo: &Repo,
    f: impl Fn(&rusqlite::Transaction<'_>, &str) -> rusqlite::Result<T> + Send + 'static,
) -> T {
    let id = squeal_keys::files::worktree_id(repo.root.to_str().unwrap());
    let mut ticket = repo
        .writer
        .submit(Job::new(id.clone(), Priority::Edit, move |tx| f(tx, &id)))
        .unwrap();
    let mut value = None;
    wait(|| match ticket.poll() {
        None => false,
        Some(Completion::Committed(v)) => {
            value = Some(v);
            true
        }
        Some(Completion::RolledBack { error, .. } | Completion::Ambiguous(error)) => {
            panic!("{error}")
        }
    });
    value.unwrap()
}

fn consumer(repo: &Repo) -> Pin {
    write(repo, |tx, id| {
        Ok(consumers::open(
            tx,
            &consumers::Key::new(id, "s", "main")?,
            &Origin::Start { source: None },
            &consumers::Facts::new(100, Harness::ClaudeCode),
        )?
        .consumer)
    })
}
fn live() -> Presence {
    let header = DaemonView::Alive {
        last_heartbeat_at: 150,
        stopping: None,
        short: None,
        late: None,
    };
    Presence {
        news: header.clone(),
        header,
        edit_down: None,
        rest: Rest::None,
        started: Some(50),
        version: Some(daemon::VERSION.into()),
        scanned: true,
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn current_failure_is_the_same_run_across_both_proofs_and_loses_the_guard_on_withdrawal() {
    let repo = Repo::live(
        "import test from 'node:test';test('red',()=>{throw Error('fail')});test('green',()=>{});",
        true,
    );
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| h.last().is_ok_and(|o| o.notifications > 0));
    let pin = consumer(&repo);
    let cut = owner.fresh(end()).unwrap();
    let stamp = || {
        repo.read(|tx| {
            tx.query_row(
                "SELECT value FROM meta WHERE key LIKE 'dev.ledger.%.stamp'",
                [],
                |r| r.get::<_, String>(0),
            )
        })
    };
    let before = stamp();
    assert!(h.recheck(cut.evidence(), end()).unwrap());
    assert_ne!(before, stamp());
    let before = stamp();
    let (rev, guard) = cut
        .project(&pin, 200, None, live(), |tx, input| {
            assert!(input.read.guard().revalidate(tx)?);
            let file = &input.evidence.files[0];
            let run = file.known.as_ref().unwrap();
            assert!(file.current);
            assert_eq!(run.checks.len(), 3);
            assert!(
                input.closures[0]
                    .as_ref()
                    .unwrap()
                    .contains(&"x.test.mjs".into())
            );
            assert_eq!(input.evidence.omitted, Some(0));
            assert_eq!(input.evidence.policy(), &input.external.policy().policy);
            assert!(run.checks.iter().any(|c| c.fingerprint.is_some()));
            assert_eq!(run.run.run_id, format!("{}-1", h.incarnation()));
            assert_eq!(run.run.worktree, input.external.worktree());
            assert_eq!(run.key.as_deref(), file.verified_key());
            assert!(
                run.checks
                    .iter()
                    .any(|c| c.outcome == squeal_engine::outcomes::Outcome::Fail)
            );
            assert_eq!(input.status.known.len(), 1);
            assert_eq!(input.status.header.installed, input.read.installed);
            assert!(input.status.header.listed);
            daemon::test_news::read(tx, &pin, 200, Some(input.evidence))?;
            Ok(input.status.revision)
        })
        .unwrap();
    assert_eq!(before, stamp());
    assert_eq!(rev, cut.evidence().revision);
    assert!(repo.read(|tx| guard.revalidate(tx)));
    write(&repo, |tx, id| {
        tx.execute(
            "UPDATE test_file_keys SET key=NULL WHERE worktree_id=?",
            [id],
        )
    });
    assert!(!repo.read(|tx| guard.revalidate(tx)));
    assert!(cut.project(&pin, 200, None, live(), |_, _| Ok(())).is_err());
    h.retire(end()).unwrap();
}

#[path = "hook_view/races.rs"]
mod races;

#[test]
fn binding_must_use_the_actual_handle_even_before_readiness() {
    let repo = Repo::new();
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    assert!(Owner::bind(&repo.scratch, &h, &s, "prior").is_err());
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    assert!(owner.inspect(std::time::Instant::now()).is_err());
    h.retire(end()).unwrap();
    assert!(Owner::bind(&repo.scratch, &h, &s, h.incarnation()).is_err());
}

#[test]
#[ignore = "requires paired Node executables"]
fn historical_failure_and_the_told_check_retired_by_a_delisting() {
    use squeal_hooks::news;
    let repo = Repo::live(
        "import test from 'node:test';test('red',()=>{throw Error('fail')});",
        true,
    );
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let pin = consumer(&repo);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| h.last().is_ok_and(|o| o.notifications > 0));
    let roots = news::TempRoots::new(&[owner.environment().temp().to_str().unwrap()]);
    let cut = owner.fresh(end()).unwrap();
    let external = owner.external(200, None, live(), end()).unwrap();
    repo.read(|tx| {
        let history = daemon::test_news::read(tx, &pin, 200, None)?;
        let snapshot = history.snapshot(&roots);
        assert!(!snapshot.fresh);
        assert!(
            snapshot
                .states
                .iter()
                .all(|s| s.validity != news::Validity::Current)
        );
        assert_eq!(external.status(tx, &pin, None)?.known.len(), 1);
        Ok(())
    });
    let (shown, _) = cut
        .project(&pin, 200, None, live(), |_, i| {
            let snapshot = i.read.snapshot(&roots);
            assert!(snapshot.states.iter().any(|s| !s.history.is_empty()));
            let plan = news::plan(&snapshot, None);
            assert_eq!(plan.entries.len(), 1);
            let patch = plan.patch;
            i.read.prepare(patch)
        })
        .unwrap();
    assert!(write(&repo, move |tx, _| match shown.advance {
        Some(at) => shown.view.commit_complete(tx, &shown.updates, &[], at),
        None => shown.view.commit(tx, &shown.updates, &[]),
    }));
    std::fs::remove_file(repo.root.join("x.test.mjs")).unwrap();
    let next = owner.fresh(end()).unwrap();
    next.project(&pin, 201, None, live(), |_, i| {
        assert!(i.evidence.files.is_empty() && i.closures.is_empty());
        assert!(i.status.known.is_empty());
        let s = i.read.snapshot(&roots);
        assert!(s.states.is_empty());
        assert!(s.view.iter().any(|t| t.seen.outcome == news::Outcome::Fail));
        Ok(())
    })
    .unwrap();
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn changed_sql_outcome_cannot_stand_in_for_the_engine_run_at_the_same_key() {
    let repo = Repo::live(
        "import test from 'node:test';test('red',()=>{throw Error('fail')});",
        true,
    );
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| h.last().is_ok_and(|o| o.notifications > 0));
    let pin = consumer(&repo);
    let cut = owner.fresh(end()).unwrap();
    let (_, guard) = cut.project(&pin, 200, None, live(), |_, _| Ok(())).unwrap();
    assert_eq!(
        write(&repo, |tx, id| {
            tx.execute(
                "UPDATE known_states SET outcome='pass' WHERE worktree_id=? AND outcome='fail'",
                [id],
            )
        }),
        1
    );
    assert!(h.confirm(cut.evidence(), end()).unwrap());
    assert!(guard.recheck(&owner).is_err());
    assert!(
        cut.project(&pin, 200, None, live(), |_, _| -> rusqlite::Result<()> {
            panic!("torn proof")
        })
        .is_err()
    );
    h.retire(end()).unwrap();
}
