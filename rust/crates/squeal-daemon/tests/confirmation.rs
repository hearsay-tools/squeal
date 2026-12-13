use squeal_daemon::{
    self as daemon,
    hook_view::{Command, Owner},
};
#[path = "registration/fixture.rs"]
#[allow(dead_code)]
mod fixture;
use daemon::{
    consumers::{self, Pin},
    context::Presence,
    writer::{Completion, Job, Priority},
};
use fixture::*;
use squeal_hooks::{Harness, Origin, header::Rest};
use squeal_presence::DaemonView;
use std::fs;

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
fn same_mtime_edit_before_watcher_delivery_revokes_denial() {
    denial(false);
}

#[test]
#[ignore = "requires paired Node executables"]
fn ignored_listing_edit_revokes_denial_without_a_numbered_revision() {
    denial(true);
}

fn denial(listing: bool) {
    const PASS: &str = "import test from 'node:test';test('works',()=>{});";
    let repo = Repo::live(PASS, true);
    let dir = repo.root.join("other");
    if listing {
        fs::write(repo.root.join(".gitignore"), "node_modules/\nother/*\n").unwrap();
        fs::create_dir(&dir).unwrap();
        write(&repo, |tx, _| {
            tx.execute(
                "INSERT INTO meta(key,value) VALUES ('observed.app',?)",
                [r#"{"x.test.mjs":["other/"]}"#],
            )
        });
    }
    let config = repo.root.join("squeal.config.json");
    let policy = fs::read_to_string(&config).unwrap().replacen(
        '{',
        r#"{"testCommand":{"denyWhenCurrent":true},"#,
        1,
    );
    fs::write(&config, policy).unwrap();
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| {
        h.hook_status(end())
            .unwrap()
            .files
            .first()
            .is_some_and(|f| f.phase == Some(squeal_scheduler::Phase::Settled))
    });
    let pin = consumer(&repo);
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let event = squeal_hooks::Event::Before {
        tool: "Bash".into(),
        command: Some(format!("{node} --test x.test.mjs").into()),
        cwd: ".".into(),
    };
    let request = Command {
        session: &repo.root,
        event: &event,
        harness: Harness::ClaudeCode,
    };
    let cut = owner.refresh(end()).unwrap();
    let (deny, guard) = cut
        .command(&pin, 200, None, live(), request)
        .unwrap()
        .unwrap();
    let authorized = || repo.read(|tx| Ok(guard.revalidate(tx)? && deny.guard.check(tx)?));
    guard.recheck(&owner).unwrap();
    assert!(authorized());
    if listing {
        fs::write(dir.join("entry"), "new").unwrap();
    } else {
        let file = repo.root.join("x.test.mjs");
        let mtime = file.metadata().unwrap().modified().unwrap();
        fs::write(&file, PASS.replace("works", "other")).unwrap();
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(mtime)
            .unwrap();
        assert_eq!(mtime, file.metadata().unwrap().modified().unwrap());
    }
    assert!(
        !(guard.recheck(&owner).is_ok() && authorized()),
        "old denial still authorized"
    );
    let changed = owner.refresh(end()).unwrap();
    if listing {
        assert_eq!(changed.evidence().revision, cut.evidence().revision);
    }
    assert_ne!(changed.evidence().files[0].key, cut.evidence().files[0].key);
    assert!(changed.evidence().withdrawals > cut.evidence().withdrawals);
    assert!(!authorized());
    h.retire(end()).unwrap();
}
