use crate::engine as fixture;
use crate::read::{commit, consumer, live, write};
use daemon::{
    consumers::{self, Pin},
    context::{Event, Presence},
    writer::{Completion, Job, Priority},
};
use fixture::*;
use squeal_daemon::{
    self as daemon,
    hook_read::Owner,
    hook_read::{Mode, News, Plan, Request},
};
use squeal_hooks::Harness;

#[test]
#[ignore = "requires paired Node executables"]
fn fresh_failure_and_withdrawal() {
    let repo = Repo::live(
        "import test from 'node:test';test('red',()=>{throw Error('fail')});",
        true,
    );
    let _guard = daemon::launch::ServerGuard::acquire(&repo.scratch).unwrap();
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let pin = consumer(&repo);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    failed(&h);
    let command = "squeal".into();
    let req = request(&pin, &command);
    let facts = req
        .observe(
            &repo.scratch,
            Mode::Fresh(&owner),
            live(),
            Plan::Facts,
            |step| {
                let facts = step.facts.as_ref().unwrap();
                assert!(facts.fresh && facts.fast.current_failure);
                step.recheck()?;
                Ok(step.guard)
            },
        )
        .unwrap();
    let peek = req
        .observe(
            &repo.scratch,
            Mode::Fresh(&owner),
            live(),
            Plan::News(news(Event::Peek)),
            |step| Ok(step.guard),
        )
        .unwrap();
    let (tests, cut) = owner
        .fresh(end())
        .unwrap()
        .project(&pin, 200, None, live(), |_, i| Ok(i.read.guard().clone()))
        .unwrap();
    assert!(repo.read(|tx| Ok(tests.revalidate(tx)?
        && cut.revalidate(tx)?
        && facts.revalidate(tx)?
        && peek.revalidate(tx)?)));
    write(&repo, move |tx, id| {
        let withdrawn = tx.execute(
            "UPDATE main.test_file_keys SET key=NULL WHERE worktree_id=?",
            [id],
        )?;
        assert_eq!(withdrawn, 1);
        assert!(!tests.revalidate(tx)?);
        assert!(!cut.revalidate(tx)?);
        assert!(!facts.revalidate(tx)?);
        assert!(!peek.revalidate(tx)?);
        Ok(())
    });
    h.retire(end()).unwrap();
}

#[test]
fn simultaneous_linked_roots_keep_distinct_clocks_and_commands() {
    use daemon::{hook_read::Presentation, hook_registration::before_engine};
    use squeal_text::zone::time_text;
    let repo = Repo::new();
    let mut a = settings(&repo.root);
    let mut b = settings(&repo.linked());
    a.env.insert("TZ".into(), "Asia/Kolkata".into());
    b.env.insert("TZ".into(), "America/New_York".into());
    before_engine(&repo.scratch, &a, |env| {
        let first = Presentation::new(env).unwrap();
        let command = "sq-a".into();
        let display = first.display(&command);
        before_engine(&repo.scratch, &b, |other| {
            assert_ne!(env.temp(), other.temp());
            let second = Presentation::new(other).unwrap();
            let path = format!("{}/flight/error.js", env.temp().display()).into();
            assert_eq!(first.roots.normalize(&path), "<tmp>/error.js");
            assert_ne!(second.roots.normalize(&path), "<tmp>/error.js");
            let peer_command = "sq-b".into();
            let peer = second.display(&peer_command);
            assert_eq!(peer.command.as_str(), Some("sq-b"));
            assert_eq!(time_text(1_750_000_000_000., peer.zone), "11:06:40");
            assert_eq!(display.command.as_str(), Some("sq-a"));
            assert_eq!(time_text(1_750_000_000_000., display.zone), "20:36:40");
            Ok(())
        })
    })
    .unwrap();
}

fn request<'a>(pin: &'a Pin, command: &'a squeal_json::JsString) -> Request<'a> {
    Request {
        pin,
        harness: Harness::ClaudeCode,
        turn: 1,
        endpoint: true,
        process: None,
        command,
        at: 200,
        end: end(),
    }
}
fn news(event: Event) -> News<'static> {
    News {
        event,
        edited: event == Event::Tool,
        at_revision: None,
        handed: None,
    }
}
fn configure(repo: &Repo, extra: &str) {
    let path = repo.root.join("squeal.config.json");
    let raw = std::fs::read_to_string(&path).unwrap();
    std::fs::write(path, raw.replacen('{', &format!("{{{extra},"), 1)).unwrap();
}

#[path = "live.rs"]
mod live_reads;

mod history;

mod first;

mod walks;

#[test]
#[ignore = "requires paired Node executables"]
fn large_walks_keep_news_and_guard_but_not_optional_coverage() {
    let repo = Repo::live("import test from 'node:test';test('pass',()=>{});", true);
    configure(
        &repo,
        r#""complexity":{"enabled":false},"lint":{"enabled":false}"#,
    );
    let _guard = daemon::launch::ServerGuard::acquire(&repo.scratch).unwrap();
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let pin = consumer(&repo);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    // Idle counts alone can precede baseline publication. Install the synthetic
    // walk after settlement, then take the cut that will actually consume it.
    wait(|| {
        h.hook_status(end()).is_ok_and(|e| {
            e.files
                .first()
                .is_some_and(|f| f.phase == Some(squeal_scheduler::Phase::Settled))
        })
    });
    write(&repo, |tx, id| {
        let walk = format!("[{}\"tail\"]", "\"src/deep/module.ts\",".repeat(250_000));
        assert_eq!(
            tx.execute(
                "UPDATE test_files SET closure_paths=? WHERE updated_by=?",
                (&walk, id)
            )?,
            1
        );
        Ok(())
    });
    let cut = owner.fresh(end()).unwrap();
    let (_, guard) = cut
        .project(&pin, 200, None, live(), |_, i| {
            assert_eq!(i.closures, &[None]);
            Ok(())
        })
        .unwrap();
    write(&repo, move |tx, id| {
        assert!(guard.revalidate(tx)?);
        // No list was read, so this one cannot change what was said (032-706).
        tx.execute("UPDATE test_files SET closure_paths=replace(closure_paths,'tail','edit') WHERE updated_by=?", [id])?;
        assert!(guard.revalidate(tx)?);
        tx.execute("DELETE FROM test_files WHERE updated_by=?", [id])?;
        assert!(!guard.revalidate(tx)?);
        Ok(())
    });
    h.retire(end()).unwrap();
}
