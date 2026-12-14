use squeal_daemon::{self as daemon, hook_read::Owner};
#[path = "registration/fixture.rs"]
#[allow(dead_code)]
mod fixture;
use fixture::*;

use daemon::{
    consumers::{self, Pin},
    context::Presence,
    writer::{Completion, Job, Priority},
};
use squeal_hooks::{Harness, Origin, header::Rest};
use squeal_presence::DaemonView;

use squeal_scheduler::Phase;
use squeal_store::repos::TestFileRef;
use std::{
    fs,
    io::ErrorKind,
    os::unix::fs::PermissionsExt,
    time::{Duration, Instant},
};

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
fn live(h: &daemon::registration::Handle) -> Presence {
    let observation = h.last().unwrap();
    assert!(observation.ready && !observation.quiet);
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
        scanned: observation.ready,
    }
}

fn budget() -> Instant {
    Instant::now() + Duration::from_secs(2)
}

const RED: &str = "import test from 'node:test';test('red',()=>{throw Error('fail')});";

#[test]
#[ignore = "requires paired Node executables"]
fn idle_proof_preserves_publication_and_does_not_run_a_miss() {
    let repo = Repo::live(RED, false);
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| h.last().is_ok_and(|o| o.ready));
    let pin = consumer(&repo);
    let before = owner.inspect(end()).unwrap();
    let submitted = repo.writer.stats().submitted;
    let cut = owner.published(end()).unwrap().unwrap();
    assert!(cut.evidence().fresh);
    assert!(!cut.evidence().files[0].current);
    let (_, guard) = cut
        .project(&pin, 200, None, live(&h), |tx, i| {
            assert!(i.read.guard().revalidate(tx)?);
            assert!(!i.evidence.files[0].current);
            assert!(i.status.keys[0].pending.is_none());
            Ok(())
        })
        .unwrap();
    assert!(repo.read(|tx| guard.revalidate(tx)));
    assert_eq!(owner.inspect(end()).unwrap(), before);
    assert!(!h.last().unwrap().running);
    assert_eq!(repo.writer.stats().submitted, submitted);
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn idle_failure_is_confirmed_but_republication_at_equal_revision_refuses() {
    let repo = Repo::live(RED, true);
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| {
        h.last()
            .is_ok_and(|o| o.ready && !o.running && o.notifications > 0)
    });
    let pin = consumer(&repo);
    let submitted = repo.writer.stats().submitted;
    let cut = owner.published(end()).unwrap().unwrap();
    let (_, guard) = cut
        .project(&pin, 200, None, live(&h), |_, i| {
            assert_eq!(i.status.known.len(), 1);
            assert!(i.evidence.files[0].current);
            assert!(
                i.evidence.files[0]
                    .known
                    .as_ref()
                    .unwrap()
                    .checks
                    .iter()
                    .any(|c| c.fingerprint.is_some())
            );
            Ok(())
        })
        .unwrap();
    guard.recheck(&owner).unwrap();
    assert_eq!(repo.writer.stats().submitted, submitted);
    // The full refresh republishes identical rows with a new ledger nonce.
    let later = owner.fresh(end()).unwrap();
    assert_eq!(later.evidence().revision, cut.evidence().revision);
    assert_eq!(later.evidence().files, cut.evidence().files);
    assert!(!h.confirm(cut.evidence(), end()).unwrap());
    assert!(!repo.read(|tx| guard.revalidate(tx)));
    assert!(
        cut.project(&pin, 200, None, live(&h), |_, _| Ok(()))
            .is_err()
    );
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn mixed_cut_does_not_wait_for_node_or_confirm_the_running_file() {
    let repo = Repo::live(BLOCK, false);
    fs::write(repo.root.join("red.test.mjs"), RED).unwrap();
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| h.last().is_ok_and(|o| o.ready));
    let request = |name: &str| {
        h.request(vec![TestFileRef::new("app", name)], 5000, end())
            .unwrap()
    };
    request("red.test.mjs");
    wait(|| owner.inspect(end()).unwrap().files[0].phase == Some(Phase::Settled));
    request("x.test.mjs");
    wait(|| h.temp().join("starts").exists());
    let pin = consumer(&repo);
    let submitted = repo.writer.stats().submitted;
    let cut = owner.published(budget()).unwrap().unwrap();
    let (_, guard) = cut
        .project(&pin, 200, None, live(&h), |_, i| {
            assert_eq!(i.status.known.len(), 1);
            assert!(i.evidence.files[0].current);
            assert!(!i.evidence.files[1].current);
            assert!(matches!(i.evidence.files[1].phase, Some(Phase::Running(_))));
            assert!(!i.evidence.files[1].current);
            assert!(i.status.keys[1].pending.is_some());
            Ok(())
        })
        .unwrap();
    assert!(h.last().unwrap().executing);
    assert_eq!(repo.writer.stats().submitted, submitted);
    assert_eq!(fs::read(h.temp().join("starts")).unwrap(), b"x");
    std::thread::scope(|scope| {
        let refresh = scope.spawn(|| h.evidence(end()).map(drop));
        wait(|| owner.inspect(end()).unwrap().refining);
        assert!(owner.published(budget()).unwrap().is_none());
        assert!(!refresh.is_finished());
        fs::write(h.temp().join("go"), "").unwrap();
        refresh.join().unwrap().unwrap();
    });
    assert!(guard.recheck(&owner).is_err());
    h.retire(end()).unwrap();
}

fn gated(repo: &Repo) -> daemon::socket::Settings {
    let mut s = settings(&repo.root);
    s.git = s.home.join("git");
    fs::write(
        &s.git,
        r#"#!/bin/sh
umask 077
if [ -e "$0.block" ]; then
    : > "$0.started"
    while [ -e "$0.block" ]; do /bin/sleep 0.01; done
fi
exec /usr/bin/git "$@"
"#,
    )
    .unwrap();
    fs::set_permissions(&s.git, fs::Permissions::from_mode(0o700)).unwrap();
    s
}

#[test]
#[ignore = "requires paired Node executables"]
fn prepublication_and_quiet_are_absent_but_retirement_is_an_error() {
    let repo = Repo::live(RED, false);
    let pool = owners(&repo);
    let s = gated(&repo);
    let gate = s.home.join("git.block");
    fs::write(&gate, "").unwrap();
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| s.home.join("git.started").exists());
    assert!(owner.published(budget()).unwrap().is_none());
    fs::remove_file(gate).unwrap();
    wait(|| h.last().is_ok_and(|o| o.quiet));
    let submitted = repo.writer.stats().submitted;
    assert!(owner.published(budget()).unwrap().is_none());
    assert!(h.last().unwrap().quiet);
    assert_eq!(repo.writer.stats().submitted, submitted);
    assert!(matches!(owner.published(Instant::now()),Err(e) if e.kind()==ErrorKind::TimedOut));
    h.retire(end()).unwrap();
    let replacement = pool.start(s.clone()).unwrap();
    assert!(matches!(owner.published(end()),Err(e) if e.kind()==ErrorKind::BrokenPipe));
    replacement.retire(end()).unwrap();
}

#[path = "published/races.rs"]
mod races;
