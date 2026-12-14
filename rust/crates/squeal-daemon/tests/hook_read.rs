use squeal_daemon::{
    self as daemon,
    hook_read::Owner,
    hook_read::{Mode, News, Plan, Request},
};
#[path = "registration/fixture.rs"]
#[allow(dead_code)]
mod fixture;
use daemon::{
    consumers::{self, Pin},
    context::{Event, Presence},
    writer::{Completion, Job, Priority},
};
use fixture::*;
use squeal_hooks::{Harness, Origin, header::Rest};
use squeal_presence::DaemonView;

fn write<T: Send + 'static>(
    repo: &Repo,
    f: impl Fn(&rusqlite::Transaction<'_>, &str) -> rusqlite::Result<T> + Send + 'static,
) -> T {
    let id = squeal_keys::files::worktree_id(repo.root.to_str().unwrap());
    commit(
        &repo.writer,
        Job::new(id.clone(), Priority::Edit, move |tx| f(tx, &id)),
    )
}
fn commit<T: Send + 'static>(writer: &daemon::writer::Writer, job: Job<T>) -> T {
    let mut ticket = writer.submit(job).unwrap();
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
    wait(|| h.last().is_ok_and(|o| o.notifications > 0));
    let command = "squeal".into();
    let req = request(&pin, &command);
    let guard = req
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
    assert!(repo.read(|tx| guard.revalidate(tx)));
    write(&repo, move |tx, id| {
        tx.execute(
            "UPDATE test_file_keys SET key=NULL WHERE worktree_id=?",
            [id],
        )?;
        assert!(!guard.revalidate(tx)?);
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

#[path = "hook_read/live.rs"]
mod live_reads;

#[path = "hook_read/history.rs"]
mod history;

#[path = "hook_read/first.rs"]
mod first;
