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
    // A timeout or a lost registration is not evidence that the drift was seen.
    let error = guard
        .recheck(&owner)
        .expect_err("old denial still authorized");
    assert!(
        error.kind() == std::io::ErrorKind::WouldBlock || error.to_string() == "engine changed"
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

#[test]
#[ignore = "requires paired Node executables"]
fn new_ignored_patch_invalidates_the_environment_without_a_revision() {
    let repo = Repo::live("import test from 'node:test';test('works',()=>{});", false);
    fs::write(repo.root.join(".gitignore"), "node_modules/\npatches/\n").unwrap();
    fs::write(
        repo.root.join("node_modules/.package-lock.json"),
        r#"{"lockfileVersion":3,"packages":{}}"#,
    )
    .unwrap();
    let patches = repo.root.join("patches");
    fs::create_dir(&patches).unwrap();
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    let before = h.evidence(end()).unwrap();
    assert!(h.confirm(&before, end()).unwrap());
    fs::write(patches.join("new.patch"), "new").unwrap();
    assert_eq!(
        h.confirm(&before, end()).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    let after = h.evidence(end()).unwrap();
    assert_eq!(before.revision, after.revision);
    assert!(after.withdrawals > before.withdrawals);
    assert_ne!(before.files[0].key, after.files[0].key);
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn unchanged_confirmation_checks_git_not_discovery_and_charges_the_original_deadline() {
    use std::{
        os::unix::fs::PermissionsExt,
        time::{Duration, Instant},
    };
    let repo = Repo::live("import test from 'node:test';test('works',()=>{});", false);
    let (pool, _) = single_slot(&repo);
    let mut s = settings(&repo.root);
    let script = |name, body| {
        let path = s.home.join(name);
        fs::write(&path, body).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        path
    };
    s.env.insert("REAL_NODE".into(), s.node.into_os_string());
    s.node = script(
        "node",
        r#"#!/bin/sh
printf n >> "$0.starts"
exec "$REAL_NODE" "$@"
"#,
    );
    s.git = script(
        "git",
        r#"#!/bin/sh
umask 077
printf g >> "$0.starts"
while [ -e "$0.block" ]; do /bin/sleep 0.01; done
exec /usr/bin/git "$@"
"#,
    );
    let starts = |name| fs::metadata(s.home.join(name)).unwrap().len();
    let h = pool.start(s.clone()).unwrap();
    let proof = h.evidence(end()).unwrap();
    let submissions = repo.writer.stats().submitted;
    let nodes = starts("node.starts");
    let git = starts("git.starts");
    for _ in 0..2 {
        assert!(h.confirm(&proof, end()).unwrap());
    }
    assert!(starts("git.starts") >= git + 4);
    assert!(nodes > 0);
    assert_eq!(nodes, starts("node.starts"));
    assert_eq!(submissions, repo.writer.stats().submitted);

    // Hold git right after the owner drained the watch. A second request
    // queued behind it must not receive a late proof. Edit while the owner
    // is still in git: no watch drain can intervene before confirmation.
    let block = s.home.join("git.block");
    fs::write(&block, "").unwrap();
    let git = starts("git.starts");
    std::thread::scope(|scope| {
        let comparing = scope.spawn(|| h.confirm(&proof, end()));
        wait(|| starts("git.starts") > git || comparing.is_finished());
        assert!(!comparing.is_finished());
        assert_eq!(
            h.confirm(&proof, Instant::now() + Duration::from_millis(50))
                .unwrap_err()
                .kind(),
            std::io::ErrorKind::TimedOut
        );
        fs::write(repo.root.join("x.test.mjs"), "// changed").unwrap();
        fs::remove_file(block).unwrap();
        assert_eq!(
            comparing.join().unwrap().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    });
    let after = h.evidence(end()).unwrap();
    assert_ne!(after.files[0].key, proof.files[0].key);
    h.retire(end()).unwrap();
}
