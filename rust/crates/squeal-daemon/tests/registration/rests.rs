//! 032-591: an owner with nothing under way sleeps, and each thing that can
//! give it work ends the sleep. The tests count the owner's turns and what
//! ended its sleeps, not CPU or time. A source that is muted is found by the
//! timer of one second, so a wake that only the timer saves is seen here.
use super::*;
use crate::{
    registration::{
        Owners,
        faults::fixture::{Repo, end, journal::PASS, settings, single_slot, wait},
    },
    writer::{Job, Priority},
};
use std::{
    fs,
    os::{fd::BorrowedFd, unix::fs::PermissionsExt},
};

#[derive(Default)]
pub(super) struct Rests {
    turns: AtomicU64,
    /// Sleeps that a change ended, and sleeps that ended by their time.
    woken: AtomicU64,
    timed: AtomicU64,
    /// Pauses of a busy owner that a ring ended.
    rung: AtomicU64,
    /// How the first sleep since `wakes` cleared it ended.
    first: Mutex<Option<bool>>,
    /// The watch, or all runners, are left out of what ends a sleep.
    no_watch: AtomicBool,
    no_runners: AtomicBool,
}
impl Rests {
    pub fn turned(&self) {
        self.turns.fetch_add(1, Ordering::SeqCst);
    }
    pub fn slept(&self, changed: bool) {
        let count = if changed { &self.woken } else { &self.timed };
        count.fetch_add(1, Ordering::SeqCst);
        self.first.lock().unwrap().get_or_insert(changed);
    }
    pub fn paused(&self, rang: bool) {
        self.rung.fetch_add(u64::from(rang), Ordering::SeqCst);
    }
    /// The watch is the first one.
    pub fn heard<'a>(&self, inputs: &[BorrowedFd<'a>]) -> Vec<BorrowedFd<'a>> {
        let muted = |i| match i {
            0 => self.no_watch.load(Ordering::SeqCst),
            _ => self.no_runners.load(Ordering::SeqCst),
        };
        let kept = inputs.iter().enumerate().filter(|(i, _)| !muted(*i));
        kept.map(|(_, fd)| *fd).collect()
    }
}

struct Case {
    // Before the repository, so that the owners end first.
    h: Handle,
    pool: Owners,
    repo: Repo,
}
impl Case {
    fn new(test: &str) -> Self {
        let case = Self::ready(test);
        case.settle();
        case
    }
    fn ready(test: &str) -> Self {
        let repo = Repo::live(test, false);
        let (pool, _) = single_slot(&repo);
        let h = pool.start(settings(&repo.root)).unwrap();
        wait(|| h.last().is_ok_and(|o| o.ready));
        Self { h, pool, repo }
    }
    fn rests(&self) -> &Rests {
        &self.h.0.shared.rests
    }
    fn timed(&self) -> u64 {
        self.rests().timed.load(Ordering::SeqCst)
    }
    fn woken(&self) -> u64 {
        self.rests().woken.load(Ordering::SeqCst)
    }
    /// Two sleeps in a row that nothing ended.
    fn settle(&self) {
        let mut before = (self.woken(), self.timed());
        wait(|| {
            let now = (self.woken(), self.timed());
            if now.0 != before.0 {
                before = now;
            }
            now.1 >= before.1 + 2
        });
    }
    fn runs(&self) -> i64 {
        let count = "SELECT count(*) FROM runs";
        self.repo.read(|tx| tx.query_row(count, [], |r| r.get(0)))
    }
    fn run(&self) {
        let file = TestFileRef::new("app", "x.test.mjs");
        self.h.request(vec![file], 2000, end()).unwrap();
        wait(|| self.runs() == 1);
        self.settle();
    }
    /// `change` gives the owner work, and `seen` tells that it has done it.
    fn wakes(&self, name: &str, muted: bool, change: impl FnOnce(), seen: impl Fn() -> bool) {
        // Right after a timer ended, so that the next one is a second away.
        let tick = self.timed();
        wait(|| self.timed() > tick);
        // Its turn after that sleep would see a stop before it sleeps again.
        wait(|| self.h.0.shared.bell.asleep());
        *self.rests().first.lock().unwrap() = None;
        change();
        wait(&seen);
        let woken = self.rests().first.lock().unwrap().unwrap();
        // Muted, the timer finds it: the source is what ended the sleep above.
        assert_eq!(woken, !muted, "{name}, muted: {muted}");
    }
}

/// 032-981. A ring meets the owner before its pause, in it, or between its
/// last look and it. One that is lost costs 20 s here.
#[test]
fn a_ring_ends_the_pause_of_a_busy_owner_wherever_it_comes() {
    const LONG: Duration = Duration::from_secs(20);
    const RINGS: u64 = 5_000;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    let temp = Arc::new(Temp::create(&root).unwrap());
    let (_handle, mail) = Handle::channel(&temp, &settings(&root), Instant::now()).unwrap();
    let bell = mail.bell().clone();
    let start = Instant::now();
    bell.ring();
    assert!(mail.next(LONG).is_none());
    let (given, seen) = (AtomicU64::new(0), AtomicU64::new(0));
    thread::scope(|all| {
        all.spawn(|| {
            for n in 1..=RINGS {
                given.store(n, Ordering::SeqCst);
                bell.ring();
                while seen.load(Ordering::SeqCst) < n {
                    thread::yield_now();
                }
            }
        });
        while seen.load(Ordering::SeqCst) < RINGS {
            assert!(mail.next(LONG).is_none());
            seen.store(given.load(Ordering::SeqCst), Ordering::SeqCst);
        }
    });
    assert!(start.elapsed() < LONG, "a ring was lost");
}

/// 032-981. Each of these waits took up to 5 ms: three writes and the answers
/// of the runner before the run of an edit, and its report and write after it.
#[test]
#[ignore = "requires paired Node executables"]
fn writes_and_answers_end_the_pauses_of_an_edit() {
    for muted in [false, true] {
        let case = Case::new(PASS);
        case.run();
        case.h.0.shared.bell.deaf.store(muted, Ordering::SeqCst);
        let rung = || case.rests().rung.load(Ordering::SeqCst);
        let before = rung();
        let text = format!("{PASS} // edited");
        fs::write(case.repo.root.join("x.test.mjs"), text).unwrap();
        // The timer finds all of it as well.
        wait(|| case.runs() == 2);
        let rung = rung() - before;
        assert_eq!(rung >= 6, !muted, "{rung} pauses, muted: {muted}");
        case.h.retire(end()).unwrap();
    }
}

/// The base made 40 turns a second for ever.
#[test]
#[ignore = "requires paired Node executables"]
fn a_worktree_with_nothing_to_do_takes_few_turns() {
    let case = Case::ready(PASS);
    // The last writes and passes after the first listing.
    thread::sleep(Duration::from_secs(1));
    let turns = || case.rests().turns.load(Ordering::SeqCst);
    let before = turns();
    thread::sleep(Duration::from_secs(3));
    let taken = turns() - before;
    assert!(taken >= 1, "status reads the age of its last observation");
    assert!(taken <= 6, "{taken} turns in 3 s");
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_ends_the_sleep() {
    for muted in [false, true] {
        let case = Case::new(PASS);
        case.rests().no_watch.store(muted, Ordering::SeqCst);
        let revision = || case.h.last().unwrap().revision;
        let before = revision();
        let edit = || fs::write(case.repo.root.join("tracked"), "edited").unwrap();
        case.wakes("edit", muted, edit, || revision() > before);
        case.h.retire(end()).unwrap();
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_request_ends_the_sleep() {
    for muted in [false, true] {
        let case = Case::new(PASS);
        case.h.0.shared.bell.deaf.store(muted, Ordering::SeqCst);
        let run = || {
            let file = TestFileRef::new("app", "x.test.mjs");
            case.h.request(vec![file], 2000, end()).unwrap();
        };
        let done = || case.runs() == 1;
        case.wakes("request", muted, run, done);
        case.h.retire(end()).unwrap();
    }
}

/// The pool's answer has the same mailbox and no request in it.
#[test]
#[ignore = "requires paired Node executables"]
fn an_answer_of_the_pool_ends_the_sleep() {
    for muted in [false, true] {
        let case = Case::new(PASS);
        case.h.0.shared.bell.deaf.store(muted, Ordering::SeqCst);
        let before = case.h.answers();
        let seen = || case.h.answers() > before;
        case.wakes("answer", muted, || case.h.answered(), seen);
        case.h.retire(end()).unwrap();
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_ends_the_sleep() {
    for muted in [false, true] {
        let case = Case::new(PASS);
        case.h.0.shared.bell.deaf.store(muted, Ordering::SeqCst);
        case.wakes("stop", muted, || case.h.stop(), || case.h.finished());
        assert!(!case.h.retire(end()).unwrap().failed);
    }
}

/// A run of the second worktree learns an input that this one did not know.
/// The store then has no key for this one's file until its owner looks again.
#[test]
#[ignore = "requires paired Node executables"]
fn a_commit_of_a_second_worktree_ends_the_sleep() {
    const LOADS: &str = r#"import test from 'node:test';import path from 'node:path';
    test('loads',async()=>{const name=path.basename(process.cwd()); await import('./'+name+'.mjs');});"#;
    for muted in [false, true] {
        let case = Case::new(LOADS);
        case.run();
        let id = layout::worktree_id_for(&case.repo.root).unwrap();
        let key = || {
            case.repo.read(|tx| {
                let sql = "SELECT key FROM test_file_keys WHERE worktree_id=?";
                tx.query_row(sql, [&id], |r| r.get::<_, Option<String>>(0))
            })
        };
        let before = key();
        assert!(before.is_some());
        case.h.0.shared.bell.deaf.store(muted, Ordering::SeqCst);
        let peer = case.repo.linked();
        let b = case.pool.start(settings(&peer)).unwrap();
        // The first owner sleeps through the start of the second one.
        wait(|| b.last().is_ok_and(|o| o.ready));
        // Deaf, it sleeps through all that the second one writes.
        if !muted {
            case.settle();
        }
        let run = || {
            let file = TestFileRef::new("app", "x.test.mjs");
            b.request(vec![file], 2000, end()).unwrap();
        };
        let seen = || {
            let now = key();
            now.is_some() && now != before
        };
        case.wakes("peer commit", muted, run, seen);
        b.retire(end()).unwrap();
        case.h.retire(end()).unwrap();
    }
}
/// Any job counts, also one that leaves this worktree's inputs alone: only a
/// look can tell.
#[test]
#[ignore = "requires paired Node executables"]
fn every_job_of_the_writer_ends_the_sleep_once() {
    let case = Case::new(PASS);
    let (woken, turns) = (case.woken(), case.rests().turns.load(Ordering::SeqCst));
    let job = Job::new("other", Priority::Ledger, |_| Ok(()));
    drop(case.repo.writer.submit(job).unwrap());
    wait(|| case.woken() > woken);
    case.settle();
    assert_eq!(case.woken(), woken + 1);
    assert!(case.rests().turns.load(Ordering::SeqCst) <= turns + 6);
    case.h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn the_death_of_a_runner_ends_the_sleep() {
    // Its descriptor tells it, and since 032-981 its ring too.
    for (muted, deaf) in [(false, false), (false, true), (true, true)] {
        let case = Case::new(PASS);
        case.run();
        case.rests().no_runners.store(muted, Ordering::SeqCst);
        let hosts = || case.h.status(true, end()).unwrap().detail.unwrap().hosts;
        let pid = hosts()[0];
        case.settle();
        case.h.0.shared.bell.deaf.store(deaf, Ordering::SeqCst);
        let kill = || {
            let pid = rustix::process::Pid::from_raw(pid as i32).unwrap();
            rustix::process::kill_process(pid, rustix::process::Signal::KILL).unwrap();
        };
        // The loss is published, and then another one lists.
        let lost = || case.h.last().unwrap().last_loss;
        case.wakes("dead runner", muted, kill, lost);
        wait(|| case.h.last().unwrap().ready);
        assert_ne!(hosts()[0], pid);
        case.h.retire(end()).unwrap();
    }
}

#[cfg(feature = "daemon-allocator")]
#[path = "pressure.rs"]
mod pressure;
