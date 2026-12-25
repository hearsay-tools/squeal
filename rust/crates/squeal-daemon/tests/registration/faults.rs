//! Deterministic cuts inside a real registration. Compiled in --lib only.
use super::*;
use crate as daemon;
use crate::writer::{Job, Priority};
#[path = "first_part.rs"]
mod first_part;
#[path = "../common/engine/mod.rs"]
pub(super) mod fixture;
#[cfg(feature = "daemon-allocator")]
#[path = "moves.rs"]
mod moves;
#[path = "publication.rs"]
mod publication;
#[path = "remote_fixture.rs"]
mod remote_fixture;
#[path = "remote_retirement.rs"]
mod remote_retirement;
#[path = "settlement.rs"]
mod settlement;
use fixture::*;
use std::{
    fs,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
};

pub(super) enum Cut {
    BeforePoll,
    Published,
    Pending,
    Fresh,
    Replied,
}
pub(super) type Probe = Box<dyn Fn(Cut, &Journal) + Send + Sync>;

fn install(pool: &mut Owners, f: impl Fn(Cut, &Journal) + Send + Sync + 'static) {
    Arc::get_mut(&mut pool.0).unwrap().probe = Box::new(f);
}

#[cfg(feature = "daemon-allocator")]
impl Owners {
    pub(crate) fn on_publication(&mut self, probe: impl Fn(&Journal) + Send + Sync + 'static) {
        install(self, move |cut, j| {
            if matches!(cut, Cut::Published) {
                probe(j);
            }
        });
    }
}

// A synchronization point with a deadline on each side so failure cannot
// strand a writer or an engine.
fn gate() -> (impl Fn() + Send + Sync, mpsc::Sender<()>) {
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    (
        move || {
            gate.lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(12))
                .unwrap()
        },
        release,
    )
}

#[test]
#[ignore = "requires paired Node executables"]
fn panic_after_local_submission_holds_temp_but_no_capacity_until_fifo_fence() {
    let repo = Repo::live(BLOCK, true);
    let peer = repo.linked();
    let (mut pool, capacity) = single_slot(&repo);
    let (block, release) = gate();
    let block = Mutex::new(Some(block));
    let writer = repo.writer.clone();
    let id = layout::worktree_id_for(&repo.root).unwrap();
    let submitted = AtomicUsize::new(0);
    install(&mut pool, move |cut, j| {
        if j.engine().worktree() != id || j.engine().pending_run().is_none() {
            return;
        }
        match cut {
            Cut::BeforePoll => {
                let Some(block) = block.lock().unwrap().take() else {
                    return;
                };
                drop(
                    writer
                        .submit(Job::new("gate", Priority::Edit, move |_| {
                            block();
                            Ok(())
                        }))
                        .unwrap(),
                );
                wait(|| writer.stats().active);
                submitted.store(1, Ordering::SeqCst);
            }
            Cut::Pending if submitted.swap(0, Ordering::SeqCst) == 1 => panic!("after submission"),
            _ => (),
        }
    });
    let a = pool.start(settings(&repo.root)).unwrap();
    wait(|| a.temp().join("starts").exists());
    let b = pool.start(settings(&peer)).unwrap();
    wait(|| b.last().is_ok_and(|o| o.ready));
    fs::write(a.temp().join("go"), "").unwrap();
    // Result and fallback fence behind the blocked transaction.
    wait(|| repo.writer.stats().depth >= 2 && a.last().is_err());
    // The run of `a` had ended: its place is free, its result is not saved
    // (032-602). The peer has the one slot, and `a` has none beside it.
    wait(|| b.temp().join("starts").exists());
    assert_eq!(capacity.usage().local, 1);
    assert!(a.temp().exists());
    assert!(a.retire(Instant::now()).is_err());
    release.send(()).unwrap();
    assert!(a.retire(end()).unwrap().failed);
    assert!(!a.temp().exists());
    fs::write(b.temp().join("go"), "").unwrap();
    let next = pool.start(settings(&repo.root)).unwrap();
    let snapshot = next.refresh(true, end()).unwrap();
    assert_eq!(snapshot.observation.notifications, 0);
    assert!(snapshot.observation.latest.is_none());
    let file = &snapshot.detail.unwrap().files[0];
    assert!(file.current);
    assert_eq!(
        file.known.as_ref().unwrap().run.run_id,
        format!("{}-1", a.incarnation())
    );
    assert!(a.status(true, end()).is_err());
    wait(|| b.last().unwrap().notifications == 1);
    b.retire(end()).unwrap();
    next.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn retirement_drops_certain_rollback_before_retry() {
    let repo = Repo::live(BLOCK, true);
    let (mut pool, capacity) = single_slot(&repo);
    let (before, submit) = gate();
    let (after, stop) = gate();
    let (signal, rx) = mpsc::channel();
    let calls = AtomicUsize::new(0);
    let writer = repo.writer.clone();
    install(&mut pool, move |cut, j| {
        if j.engine().pending_run().is_none() {
            return;
        }
        match cut {
            Cut::BeforePoll if calls.load(Ordering::SeqCst) == 0 => {
                signal.send(0).unwrap();
                before();
            }
            Cut::Pending => match calls.fetch_add(1, Ordering::SeqCst) {
                0 => {
                    wait(|| writer.stats().failures == 1);
                    crate::journal::fence(&writer, j.engine().worktree()).unwrap();
                }
                1 => {
                    signal.send(1).unwrap();
                    after();
                }
                _ => (),
            },
            _ => (),
        }
    });
    let a = pool.start(settings(&repo.root)).unwrap();
    fs::write(a.temp().join("go"), "").unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(10)).unwrap(), 0);
    let db = repo.fault_db();
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    submit.send(()).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(10)).unwrap(), 1);
    db.execute_batch("ROLLBACK").unwrap();
    let stats = repo.writer.stats();
    assert_eq!(stats.busy_attempts, 7);
    // Its run has ended, so the unsaved result holds no place (032-602).
    assert_eq!(capacity.usage().local, 0);
    assert_eq!(a.last().unwrap().notifications, 0);
    assert!(pool.start(settings(&repo.root)).is_err());
    let id = layout::worktree_id_for(&repo.root).unwrap();
    let (key, _) = row(&repo, &id);
    assert!(key.is_some());
    a.stop();
    stop.send(()).unwrap();
    assert!(!a.retire(end()).unwrap().failed);
    // 032-394: the rolled-back flight is handed over before the fence (a
    // Ledger job, journal::owed). No retired retry, no publication.
    let retired = repo.writer.stats();
    assert_eq!(
        (retired.submitted, retired.fences, retired.commits),
        (stats.submitted + 2, stats.fences + 1, stats.commits + 1),
        "only the handover and the fence"
    );
    assert_eq!(
        (retired.failures, retired.ambiguous, retired.busy_attempts),
        (stats.failures, stats.ambiguous, stats.busy_attempts)
    );
    assert_eq!(runs(&repo), 0);
    assert_eq!(row(&repo, &id), (key.clone(), Some("queued".into())));
    assert_eq!(capacity.usage(), Default::default());
    let b = pool.start(settings(&repo.root)).unwrap();
    wait(|| b.temp().join("starts").exists());
    assert!(
        b.status(true, end()).unwrap().detail.unwrap().files[0]
            .known
            .is_none()
    );
    fs::write(b.temp().join("go"), "").unwrap();
    wait(|| b.last().unwrap().notifications == 1);
    // Settled with nothing queued: the owed debt and the baseline miss ran once.
    let run = format!("{}-1", b.incarnation());
    wait(|| {
        let file = b
            .status(true, end())
            .unwrap()
            .detail
            .unwrap()
            .files
            .remove(0);
        !b.last().unwrap().running
            && matches!(file.phase, None | Some(squeal_scheduler::Phase::Settled))
            && file.known.is_some_and(|k| k.run.run_id == run)
    });
    assert_eq!(fs::read_to_string(b.temp().join("starts")).unwrap(), "x");
    assert_eq!(runs(&repo), 1);
    // Even without live claims, this accepted run settles the inherited debt.
    assert_eq!(row(&repo, &id), (key, None));
    b.retire(end()).unwrap();
}

// 032-546: stable, or a large write of another worktree, can hold the store
// for seconds. The run that ends meanwhile is saved after it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_foreign_writer_for_ten_seconds_loses_no_run() {
    let repo = Repo::live(BLOCK, true);
    let peer = repo.linked();
    let (pool, capacity) = single_slot(&repo);
    let b = pool.start(settings(&peer)).unwrap();
    wait(|| b.temp().join("starts").exists());
    let db = repo.fault_db();
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    fs::write(b.temp().join("go"), "").unwrap();
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(b.last().unwrap().notifications, 0);
    }
    assert!(repo.writer.stats().busy_attempts > 7 * 3);
    db.execute_batch("ROLLBACK").unwrap();
    wait(|| b.last().unwrap().notifications == 1);
    let file = &b.status(true, end()).unwrap().detail.unwrap().files[0];
    assert!(file.current);
    let run = &file.known.as_ref().unwrap().run.run_id;
    assert_eq!(*run, format!("{}-1", b.incarnation()));
    let id = layout::worktree_id_for(&peer).unwrap();
    assert!(matches!(row(&repo, &id), (Some(_), None)));
    b.retire(end()).unwrap();
    assert_eq!(capacity.usage(), Default::default());
}

fn row(repo: &Repo, id: &str) -> (Option<String>, Option<String>) {
    repo.read(|tx| {
        tx.query_row(
            "SELECT key,pending FROM test_file_keys WHERE worktree_id=? AND path='x.test.mjs'",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    })
}

fn runs(repo: &Repo) -> i64 {
    repo.read(|tx| tx.query_row("SELECT count(*) FROM runs", [], |r| r.get(0)))
}

#[test]
#[ignore = "requires paired Node executables"]
fn peer_growth_after_snapshot_forces_another_reconciliation() {
    peer_growth(|h, refresh| {
        let snapshot = if refresh {
            h.refresh(true, end())
        } else {
            h.status(true, end())
        };
        let file = snapshot.unwrap().detail.unwrap().files.remove(0);
        (file.key, file.current, file.known, None)
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn peer_growth_after_projection_forces_another_reconciliation() {
    peer_growth(|h, refresh| {
        let snapshot = if refresh {
            h.projected_refresh(true, end())
        } else {
            h.projected_status(true, end())
        };
        let file = snapshot.unwrap().detail.unwrap().unwrap().files.remove(0);
        (file.key, file.current, file.known, None)
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn peer_growth_after_hook_projection_forces_another_reconciliation() {
    peer_growth(|h, _| {
        let snapshot = h.evidence(end()).unwrap();
        let file = snapshot.files.into_iter().next().unwrap();
        assert!(snapshot.fresh);
        assert!(snapshot.growth.is_some());
        (file.key, file.current, file.known, snapshot.growth)
    });
}

type Observed<K> = (String, bool, Option<K>, Option<u64>);
fn peer_growth<K: Send + PartialEq + std::fmt::Debug + 'static>(
    observe: fn(&Handle, bool) -> Observed<K>,
) {
    let repo = Repo::live(
        r#"import test from 'node:test';import path from 'node:path';
    test('loads',async()=>{const name=path.basename(process.cwd()); await import('./'+name+'.mjs');});"#,
        false,
    );
    let peer = repo.linked();
    let (mut pool, _) = single_slot(&repo);
    let (pause, resume) = gate();
    let (signal, rx) = mpsc::channel();
    let armed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let trigger = armed.clone();
    let id = layout::worktree_id_for(&repo.root).unwrap();
    install(&mut pool, move |cut, j| {
        if matches!(cut, Cut::Fresh)
            && j.engine().worktree() == id
            && trigger.swap(false, Ordering::SeqCst)
        {
            signal.send(()).unwrap();
            pause();
        }
    });
    let settle = |h: &Handle| {
        wait(|| h.last().is_ok_and(|o| o.ready));
        h.request(
            vec![squeal_store::repos::TestFileRef::new("app", "x.test.mjs")],
            2000,
            end(),
        )
        .unwrap();
        wait(|| h.status(true, end()).unwrap().detail.unwrap().files[0].current);
    };
    let a = pool.start(settings(&repo.root)).unwrap();
    settle(&a);
    let (key, current, history, growth) = observe(&a, false);
    assert!(current && history.is_some());
    armed.store(true, Ordering::SeqCst);
    let waiter = a.clone();
    let reply = thread::spawn(move || observe(&waiter, true));
    rx.recv_timeout(Duration::from_secs(10)).unwrap();
    // No engine step or ordinary sync between the peer write and our reply.
    let b = pool.start(settings(&peer)).unwrap();
    settle(&b);
    let compact = a.status(false, end()).unwrap();
    assert!(compact.detail.is_none());
    assert!(a.projected_status(false, end()).unwrap().detail.is_none());
    resume.send(()).unwrap();
    let (new_key, current, new_history, new_growth) = reply.join().unwrap();
    if let Some(before) = growth {
        let stamp = repo.read(crate::inventory::stamp);
        assert!(stamp > before);
        assert_eq!(new_growth, Some(stamp));
    }
    assert_ne!(key, new_key);
    assert!(!current);
    assert_eq!(history, new_history);
    a.retire(end()).unwrap();
    b.retire(end()).unwrap();
    let restarted = pool.start(settings(&repo.root)).unwrap();
    assert_eq!(
        restarted
            .refresh(true, end())
            .unwrap()
            .detail
            .unwrap()
            .files[0]
            .key,
        new_key
    );
    restarted.retire(end()).unwrap();
}

#[test]
fn full_mailbox_rejects_more_calls_without_blocking_stop() {
    let repo = Repo::new();
    let mut pool = owners(&repo);
    let (paused, resume) = gate();
    let (signal, rx) = mpsc::channel();
    let count = AtomicUsize::new(0);
    install(&mut pool, move |cut, _| {
        if matches!(cut, Cut::Pending) && count.fetch_add(1, Ordering::SeqCst) == 0 {
            signal.send(()).unwrap();
            paused();
        }
    });
    let h = pool.start(settings(&repo.root)).unwrap();
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    for _ in 0..16 {
        let short = Instant::now() + Duration::from_millis(10);
        assert_eq!(
            h.status(true, short).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
    }
    assert_eq!(
        h.refresh(false, end()).unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    h.stop();
    resume.send(()).unwrap();
    assert!(!h.retire(end()).unwrap().failed);
}
