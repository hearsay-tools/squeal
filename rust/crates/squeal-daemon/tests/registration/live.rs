use super::fixture::*;
use squeal_daemon::{
    registration::Handle,
    writer::{Completion, Job, Priority},
};
use squeal_engine::assembly::FileStatus;
use std::{
    fs,
    process::Command,
    sync::mpsc,
    time::{Duration, Instant},
};

fn file(h: &Handle) -> FileStatus {
    h.status(true, end())
        .unwrap()
        .detail
        .unwrap()
        .files
        .remove(0)
}
fn starts(h: &Handle) -> bool {
    h.temp().join("starts").exists()
}
fn release(h: &Handle) {
    fs::write(h.temp().join("go"), "").unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn linked_backlogs_race_one_slot_then_edits_can_exceed_it() {
    let repo = Repo::live(BLOCK, true);
    let peer = repo.linked();
    // macOS tells late of files written just before the watcher starts. One that is
    // told during the first run costs a second one, and this test counts the runs.
    if cfg!(target_os = "macos") {
        std::thread::sleep(Duration::from_millis(500));
    }
    let (pool, capacity) = single_slot(&repo);
    let a = pool.start(settings(&repo.root)).unwrap();
    let b = pool.start(settings(&peer)).unwrap();
    wait(|| starts(&a) || starts(&b));
    let (holder, other, root) = if starts(&a) {
        (&a, &b, &repo.root)
    } else {
        (&b, &a, &peer)
    };
    wait(|| other.last().is_ok_and(|o| o.ready));
    let first = other.last().unwrap().at_ms;
    wait(|| other.last().unwrap().at_ms >= first + 75);
    assert!(!starts(other));
    assert!(!other.last().unwrap().running);
    assert_eq!(capacity.usage().local, 1);
    assert_eq!(capacity.usage().unleased, 0);
    release(holder);
    wait(|| starts(other));
    // The slot is free when the run ends, before its results are saved and told.
    wait(|| holder.last().unwrap().notifications > 0);
    assert_eq!(holder.last().unwrap().notifications, 1);
    assert_eq!(fs::read(holder.temp().join("starts")).unwrap(), b"x");
    assert!(file(holder).current);
    // No new handle input. A native edit still runs while its peer holds Local.
    fs::remove_file(holder.temp().join("go")).unwrap();
    fs::write(root.join("x.test.mjs"), format!("{BLOCK}\n// edit")).unwrap();
    wait(|| fs::read(holder.temp().join("starts")).unwrap() == b"xx");
    let usage = capacity.usage();
    assert_eq!((usage.local, usage.unleased), (1, 1));
    release(other);
    release(holder);
    wait(|| file(holder).current && file(other).current);
    assert_eq!(holder.last().unwrap().notifications, 1);
    assert_eq!(other.last().unwrap().notifications, 1);
    assert_eq!(capacity.usage(), Default::default());
    a.retire(end()).unwrap();
    b.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn writer_delay_blocks_refresh_and_replacement_not_last_observation_or_polls() {
    let repo = Repo::live(BLOCK, false);
    let pool = owners(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    let first = h.refresh(false, end()).unwrap().observation;
    assert!(first.ready);
    let (send, recv) = mpsc::channel();
    let _ticket = repo
        .writer
        .submit(Job::new("gate", Priority::Edit, move |_| {
            recv.recv_timeout(Duration::from_secs(5)).unwrap();
            Ok(())
        }))
        .unwrap();
    wait(|| repo.writer.stats().active);
    // An idle refresh needs no write. Queue a revision behind the gate.
    fs::write(repo.root.join("x.test.mjs"), format!("{BLOCK}\n// edit")).unwrap();
    let short = || Instant::now() + Duration::from_millis(150);
    assert_eq!(
        h.refresh(false, short()).unwrap_err().kind(),
        std::io::ErrorKind::TimedOut
    );
    let delayed = h.status(false, short()).unwrap().observation;
    assert!(delayed.pending && !delayed.ready);
    wait(|| h.last().unwrap().at_ms > delayed.at_ms + 10);
    assert!(h.retire(short()).is_err());
    assert!(h.temp().exists());
    assert!(h.last().is_err());
    assert!(pool.start(settings(&repo.root)).is_err());
    send.send(()).unwrap();
    assert!(!h.retire(end()).unwrap().failed);
    assert!(!h.temp().exists());
    let next = pool.start(settings(&repo.root)).unwrap();
    h.retire(end()).unwrap();
    assert!(next.refresh(true, end()).unwrap().observation.ready);
    assert!(next.temp().exists());
    next.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn lost_busy_host_is_not_a_pass_and_later_recovers() {
    let repo = Repo::live(BLOCK, true);
    let (pool, capacity) = single_slot(&repo);
    let a = pool.start(settings(&repo.root)).unwrap();
    wait(|| starts(&a));
    let host = a.status(true, end()).unwrap().detail.unwrap().hosts[0];
    assert!(host > 1);
    assert!(
        Command::new("/bin/kill")
            .env_clear()
            .args(["-KILL", &host.to_string()])
            .status()
            .unwrap()
            .success()
    );
    wait(|| a.last().unwrap().last_loss);
    assert!(!file(&a).current);
    release(&a);
    fs::write(
        repo.root.join("x.test.mjs"),
        "import test from 'node:test'; test('recovered',()=>{});",
    )
    .unwrap();
    wait(|| file(&a).current);
    assert_eq!(capacity.usage(), Default::default());
    assert_ne!(
        a.status(true, end()).unwrap().detail.unwrap().hosts[0],
        host
    );
    assert!(!a.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables"]
fn ambiguous_write_can_only_recover_through_new_seed_and_incarnation() {
    let repo = Repo::live(BLOCK, true);
    let (pool, capacity) = single_slot(&repo);
    let a = pool.start(settings(&repo.root)).unwrap();
    wait(|| starts(&a));
    let mut ticket=repo.writer.submit(Job::new("fault",Priority::Edit,|tx|tx.execute_batch(
        "CREATE TEMP TRIGGER fault AFTER INSERT ON main.transitions BEGIN SELECT RAISE(ROLLBACK,'injected error'); END;"
    ))).unwrap();
    wait(|| match ticket.poll() {
        None => false,
        Some(Completion::Committed(())) => true,
        other => panic!("{other:?}"),
    });
    release(&a);
    wait(|| a.finished());
    assert!(a.retire(end()).unwrap().failed);
    assert_eq!(repo.writer.stats().ambiguous, 1);
    assert_eq!(capacity.usage(), Default::default());
    assert!(a.last().is_err());
    let b = pool.start(settings(&repo.root)).unwrap();
    wait(|| starts(&b));
    assert!(file(&b).known.is_none());
    assert_eq!(b.last().unwrap().notifications, 0);
    release(&b);
    wait(|| b.last().unwrap().notifications == 1);
    assert!(b.last().unwrap().latest.is_some());
    // The new failure runs once more.
    wait(|| !file(&b).looks_again);
    let known = file(&b).known.unwrap();
    assert_eq!(known.run.run_id, format!("{}-2", b.incarnation()));
    b.retire(end()).unwrap();
    // Reconstruct the clone pool too. The next local sequence starts at one again.
    drop(pool);
    let pool = squeal_daemon::registration::Owners::new(
        repo.scratch.clone(),
        repo.writer.clone(),
        capacity,
        b.temp().parent().unwrap().into(),
        Duration::from_secs(2),
    )
    .unwrap();
    let c = pool.start(settings(&repo.root)).unwrap();
    let recovered = c.refresh(true, end()).unwrap();
    assert_eq!(
        recovered.detail.unwrap().files[0].known.as_ref(),
        Some(&known)
    );
    assert_eq!(recovered.observation.notifications, 0);
    assert!(b.last().is_err());
    assert_ne!(b.incarnation(), c.incarnation());
    fs::write(repo.root.join("x.test.mjs"), format!("{BLOCK}\n// B")).unwrap();
    wait(|| starts(&c));
    release(&c);
    wait(|| file(&c).current);
    assert_eq!(
        file(&c).known.unwrap().run.run_id,
        format!("{}-1", c.incarnation())
    );
    let n: i64 = repo.read(|tx| tx.query_row("SELECT count(*) FROM runs", [], |r| r.get(0)));
    assert_eq!(n, 3);
    c.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn old_report_polled_behind_delayed_revision_holds_no_place_and_is_not_current() {
    let repo = Repo::live(BLOCK, true);
    let (pool, capacity) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    wait(|| starts(&h));
    let (send, recv) = mpsc::channel();
    let _ticket = repo
        .writer
        .submit(Job::new("gate", Priority::Edit, move |_| {
            recv.recv_timeout(Duration::from_secs(8)).unwrap();
            Ok(())
        }))
        .unwrap();
    wait(|| repo.writer.stats().active);
    fs::write(
        repo.root.join("x.test.mjs"),
        "import test from 'node:test';test('new',()=>{});",
    )
    .unwrap();
    wait(|| h.last().unwrap().pending);
    release(&h);
    wait(|| !h.last().unwrap().executing);
    let held = h.last().unwrap();
    assert!(held.running && held.pending && !held.ready);
    assert_eq!(held.revision, 0);
    // Its run has ended, so the unsaved result holds no place (032-602).
    wait(|| capacity.usage().local == 0);
    assert!(!file(&h).current);
    send.send(()).unwrap();
    wait(|| file(&h).current);
    let fresh = h.refresh(true, end()).unwrap();
    assert_eq!(fresh.observation.revision, 1);
    assert_eq!(fresh.observation.notifications, 0, "barred failing report");
    assert_eq!(capacity.usage(), Default::default());
    let n: i64 = repo.read(|tx| tx.query_row("SELECT count(*) FROM runs", [], |r| r.get(0)));
    assert_eq!(n, 2);
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn unused_policy_wakes_before_owner_quiet_timer() {
    let repo = Repo::live(BLOCK, false);
    let config = repo.root.join("squeal.config.json");
    let policy = fs::read_to_string(&config).unwrap().replacen(
        '{',
        r#"{"daemon":{"unusedExitMinutes":0.002},"#,
        1,
    );
    fs::write(config, policy).unwrap();
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    let first = h.refresh(false, end()).unwrap().observation;
    assert!(!first.idle_due);
    wait(|| h.last().unwrap().idle_due);
    let idle = h.last().unwrap();
    assert!(idle.at_ms >= first.at_ms);
    assert!(idle.quiet);
    assert_eq!(idle.hosts, 0);
    assert!(!h.refresh(false, end()).unwrap().observation.quiet);
    h.retire(end()).unwrap();
}
