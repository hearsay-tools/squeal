//! Deterministic cuts inside a real registration. Compiled in --lib only.
use super::*;
use crate as daemon;
use crate::writer::{Job, Priority};
#[path = "edit_writes.rs"]
mod edit_writes;
#[path = "first_part.rs"]
mod first_part;
#[path = "../common/engine/mod.rs"]
pub(super) mod fixture;
#[path = "held.rs"]
mod held;
#[path = "later.rs"]
mod later;
#[cfg(feature = "daemon-allocator")]
#[path = "moved_node.rs"]
mod moved_node;
#[cfg(feature = "daemon-allocator")]
#[path = "moves.rs"]
mod moves;
#[path = "panicked.rs"]
mod panicked;
#[path = "publication.rs"]
mod publication;
#[path = "remote_fixture.rs"]
mod remote_fixture;
#[path = "remote_retirement.rs"]
mod remote_retirement;
#[path = "settlement.rs"]
mod settlement;
#[path = "shared_look.rs"]
mod shared_look;
use fixture::*;
use squeal_engine::assembly::Write;
use std::{
    fs,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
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
pub(super) type Probe = Box<dyn Fn(Cut, &mut Journal) + Send + Sync>;

fn install(pool: &mut Owners, f: impl Fn(Cut, &mut Journal) + Send + Sync + 'static) {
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
fn retirement_saves_a_result_that_was_rolled_back() {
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
    // A runner's note sent before the gate must not meet the lock too.
    wait(|| {
        let stats = repo.writer.stats();
        stats.depth == 0 && !stats.active
    });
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
    // 032-739: the stop still writes the result of the run that had ended, once.
    let retired = repo.writer.stats();
    assert_eq!(
        (retired.submitted, retired.fences, retired.commits),
        (stats.submitted + 3, stats.fences + 1, stats.commits + 2),
        "only the retry, the end of the unfinished work (032-885) and the fence"
    );
    assert_eq!(
        (retired.failures, retired.ambiguous, retired.busy_attempts),
        (stats.failures, stats.ambiguous, stats.busy_attempts)
    );
    assert_eq!(runs(&repo), 1);
    assert_eq!(row(&repo, &id), (key, None));
    assert_eq!(capacity.usage(), Default::default());
    // The next owner has it, and runs nothing.
    let b = pool.start(settings(&repo.root)).unwrap();
    wait(|| b.last().is_ok_and(|o| o.ready));
    let file = b
        .status(true, end())
        .unwrap()
        .detail
        .unwrap()
        .files
        .remove(0);
    assert_eq!(
        file.known.unwrap().run.run_id,
        format!("{}-1", a.incarnation())
    );
    assert!(file.current && !b.temp().join("starts").exists());
    b.stop();
    assert!(!b.retire(end()).unwrap().failed);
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
/// It loads a file that only the peer's tree can have.
const BY_TREE: &str = r#"import test from 'node:test';import path from 'node:path';
    test('loads',async()=>{const name=path.basename(process.cwd()); await import('./'+name+'.mjs');});"#;

fn peer_growth<K: Send + PartialEq + std::fmt::Debug + 'static>(
    observe: fn(&Handle, bool) -> Observed<K>,
) {
    grown_by_peer(observe, BY_TREE, true);
    // A name that is nowhere here gives no other key (032-1220).
    let nowhere = r#"import test from 'node:test';import path from 'node:path';
    test('loads',async()=>{const name=path.basename(process.cwd());
    await import('./'+(name==='repo' ? name : 'none/file')+'.mjs').catch(()=>{});});"#;
    grown_by_peer(observe, nowhere, false);
}

/// A worktree with a current result, and a peer that has run nothing yet.
struct Beside {
    repo: Repo,
    peer: std::path::PathBuf,
    pool: Owners,
    a: Handle,
    armed: Arc<AtomicBool>,
    fresh: mpsc::Receiver<()>,
    resume: mpsc::Sender<()>,
    kept: Arc<AtomicBool>,
}

impl Beside {
    fn new(test: &str) -> Self {
        let repo = Repo::live(test, false);
        let peer = repo.linked();
        let (mut pool, _) = single_slot(&repo);
        let (pause, resume) = gate();
        let (signal, fresh) = mpsc::channel();
        let armed = Arc::new(AtomicBool::new(false));
        let trigger = armed.clone();
        let id = layout::worktree_id_for(&repo.root).unwrap();
        let kept = Arc::new(AtomicBool::new(false));
        let seen = kept.clone();
        install(&mut pool, move |cut, j| {
            if matches!(j.engine().pending(), Some((_, Write::Kept(..))))
                && j.engine().worktree() == id
            {
                seen.store(true, Ordering::SeqCst);
            }
            if matches!(cut, Cut::Fresh)
                && j.engine().worktree() == id
                && trigger.swap(false, Ordering::SeqCst)
            {
                signal.send(()).unwrap();
                pause();
            }
        });
        let a = pool.start(settings(&repo.root)).unwrap();
        settle(&a);
        Self {
            repo,
            peer,
            pool,
            a,
            armed,
            fresh,
            resume,
            kept,
        }
    }

    /// The reply of `a`, whose peer stores its first run between the projection and the last
    /// check of it.
    fn ask<T: Send + 'static>(&mut self, ask: impl FnOnce(&Handle) -> T + Send + 'static) -> T {
        let stamp = self.repo.read(crate::inventory::stamp);
        self.armed.store(true, Ordering::SeqCst);
        let waiter = self.a.clone();
        let reply = thread::spawn(move || ask(&waiter));
        self.fresh.recv_timeout(Duration::from_secs(10)).unwrap();
        // No engine step or ordinary sync between the peer write and our reply.
        let b = self.pool.start(settings(&self.peer)).unwrap();
        settle(&b);
        let compact = self.a.status(false, end()).unwrap();
        assert!(compact.detail.is_none());
        let projected = self.a.projected_status(false, end()).unwrap();
        assert!(projected.detail.is_none());
        assert!(self.repo.read(crate::inventory::stamp) > stamp);
        self.resume.send(()).unwrap();
        let said = reply.join().unwrap();
        b.retire(end()).unwrap();
        said
    }
}

fn settle(h: &Handle) {
    wait(|| h.last().is_ok_and(|o| o.ready));
    let file = squeal_store::repos::TestFileRef::new("app", "x.test.mjs");
    h.request(vec![file], 2000, end()).unwrap();
    wait(|| h.status(true, end()).unwrap().detail.unwrap().files[0].current);
}

fn grown_by_peer<K: Send + PartialEq + std::fmt::Debug + 'static>(
    observe: fn(&Handle, bool) -> Observed<K>,
    test: &str,
    other: bool,
) {
    let mut beside = Beside::new(test);
    let (key, current, history, growth) = observe(&beside.a, false);
    assert!(current && history.is_some());
    let (new_key, current, new_history, new_growth) = beside.ask(move |h| observe(h, true));
    if let Some(before) = growth {
        let stamp = beside.repo.read(crate::inventory::stamp);
        assert!(stamp > before);
        assert_eq!(new_growth, Some(stamp));
    }
    assert_eq!(key != new_key, other);
    assert_eq!(current, !other);
    assert_eq!(beside.kept.load(Ordering::SeqCst), !other);
    assert_eq!(history, new_history);
    beside.a.retire(end()).unwrap();
    let restarted = beside.pool.start(settings(&beside.repo.root)).unwrap();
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
