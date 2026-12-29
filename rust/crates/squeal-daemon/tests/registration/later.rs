//! 032-1085: a worktree that has listed gets what another one stores later.
use super::*;
use squeal_engine::{assembly::FileStatus, outcomes::Outcome};
use squeal_store::repos::TestFileRef;
use std::{
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

#[path = "later/carry.rs"]
mod carry;

const A: &str = "a.test.mjs";
const X: &str = "x.test.mjs";
const PASS: &str = "import test from 'node:test';test('works',()=>{});";
const FAIL: &str = "import test from 'node:test';test('works',()=>{throw Error('red')});";

fn id(root: &Path) -> String {
    layout::worktree_id_of_real_path(root.to_str().unwrap())
}

/// Two worktrees that look up only. `here` has listed, and only the result of
/// `A` is there to take over. `meanwhile`: it came between that listing's look
/// at the store and its publication.
struct Two {
    here: Handle,
    there: Handle,
    pool: Owners,
    peer: PathBuf,
    repo: Repo,
}
impl Two {
    fn new(
        test: &str,
        meanwhile: bool,
        pool: impl Fn(&Repo) -> Owners,
        probe: impl Fn(&Path, Cut, &mut Journal) + Send + Sync + 'static,
    ) -> Self {
        let (two, release) = Self::paused(test, pool, probe);
        if !meanwhile {
            release.send(()).unwrap();
            ready(&two.here);
        }
        two.run(A);
        if meanwhile {
            release.send(()).unwrap();
        }
        wait(|| {
            let files = two.here.status(true, end()).unwrap().detail.unwrap().files;
            files.iter().any(|f| f.file.path == A && f.current)
        });
        assert_eq!(from(&file(&two.here, A)), id(&two.repo.root));
        assert!(file(&two.here, X).known.is_none());
        two
    }

    fn paused(
        test: &str,
        pool: impl Fn(&Repo) -> Owners,
        probe: impl Fn(&Path, Cut, &mut Journal) + Send + Sync + 'static,
    ) -> (Self, mpsc::Sender<()>) {
        let repo = Repo::live(test, false);
        fs::write(repo.root.join(A), PASS).unwrap();
        let git = |args: &[&str]| crate::common::git(&repo.root, args);
        git(&["add", "."]);
        let who = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
        git(&[&who[..], &["commit", "-qm", "two"]].concat());
        let peer = repo.linked();
        let mut pool = pool(&repo);
        let root = peer.clone();
        let (pause, release) = gate();
        let (paused, reached) = mpsc::channel();
        let first = AtomicBool::new(true);
        install(&mut pool, move |cut, j| {
            if j.engine().worktree() == id(&root) {
                // Its first listing has read the store, and is not saved yet.
                let listed = saves(j) && matches!(cut, Cut::BeforePoll);
                if listed && first.swap(false, Ordering::SeqCst) {
                    paused.send(()).unwrap();
                    pause();
                }
                probe(&root, cut, j);
            }
        });
        // What each test reads at run time is known to the clone, from another
        // content. The first run of a file makes every worktree list it again.
        let warm = peer.with_file_name("warm");
        git(&["worktree", "add", "-q", "--detach", "../warm"]);
        fs::create_dir(warm.join("node_modules")).unwrap();
        for name in [A, X] {
            let text = fs::read_to_string(warm.join(name)).unwrap();
            fs::write(warm.join(name), format!("{text}// before")).unwrap();
        }
        let first = pool.start(settings(&warm)).unwrap();
        for name in [A, X] {
            run(&first, name);
        }
        assert!(!first.retire(end()).unwrap().failed);
        let there = pool.start(settings(&repo.root)).unwrap();
        ready(&there);
        let two = Self {
            here: pool.start(settings(&peer)).unwrap(),
            there,
            pool,
            peer,
            repo,
        };
        reached.recv_timeout(Duration::from_secs(12)).unwrap();
        (two, release)
    }
    /// The other worktree runs this file.
    fn run(&self, name: &str) {
        run(&self.there, name);
    }
    fn runs_here(&self) -> i64 {
        let sql = "SELECT count(*) FROM runs WHERE worktree_id=?";
        (self.repo).read(|tx| tx.query_row(sql, [id(&self.peer)], |r| r.get(0)))
    }
    fn end(self) {
        for h in [self.here, self.there] {
            assert!(!h.retire(end()).unwrap().failed);
        }
    }
}
fn run(h: &Handle, name: &str) {
    // After a listing of what is on the disk now.
    h.refresh(false, end()).unwrap();
    let files = vec![TestFileRef::new("app", name)];
    h.request(files, 2000, end()).unwrap();
    wait(|| file(h, name).current && !file(h, name).looks_again);
}
fn saves(j: &Journal) -> bool {
    use squeal_engine::assembly::Write;
    matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
}
fn ready(h: &Handle) {
    wait(|| h.last().is_ok_and(|o| o.ready));
}
/// Without a request for a listing.
fn file(h: &Handle, name: &str) -> FileStatus {
    let files = h.status(true, end()).unwrap().detail.unwrap().files;
    let mut files = files.into_iter().filter(|f| f.file.path == name);
    files.next().unwrap()
}
fn from(f: &FileStatus) -> &str {
    &f.known.as_ref().unwrap().run.worktree
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_later_result_of_another_worktree_is_taken_over_without_a_run() {
    let listings = Arc::new(AtomicUsize::new(0));
    let count = listings.clone();
    let two = Two::new(
        PASS,
        false,
        |repo| single_slot(repo).0,
        move |_, cut, j| {
            if matches!(cut, Cut::BeforePoll) && saves(j) {
                count.fetch_add(1, Ordering::SeqCst);
            }
        },
    );
    two.run(X);
    wait(|| file(&two.here, X).current);
    assert_eq!(from(&file(&two.here, X)), id(&two.repo.root));
    assert_eq!(two.runs_here(), 0);
    // Nothing new is stored: no further listing.
    let before = listings.load(Ordering::SeqCst);
    thread::sleep(Duration::from_secs(4));
    assert_eq!(listings.load(Ordering::SeqCst), before);
    two.end();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_result_stored_while_the_first_listing_is_saved_is_not_missed() {
    let two = Two::new(PASS, true, |repo| single_slot(repo).0, |_, _, _| {});
    assert_eq!(two.runs_here(), 0);
    two.end();
}

/// 001-170: it is run here before it counts.
#[test]
#[ignore = "requires paired Node executables"]
fn a_later_failure_of_another_worktree_runs_here_first() {
    let two = Two::new(FAIL, false, |repo| single_slot(repo).0, |_, _, _| {});
    two.run(X);
    wait(|| {
        let f = file(&two.here, X);
        // Never the other one's.
        assert!(f.known.is_none() || from(&f) == id(&two.peer));
        f.current
    });
    let states = file(&two.here, X).known.unwrap().states;
    assert!(states.iter().any(|s| s.outcome == Outcome::Fail));
    assert!(two.runs_here() > 0);
    two.end();
}

/// The result is stored for the content that this worktree had when it was
/// told. The edit comes when the listing for it has begun.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_between_the_look_and_the_listing_keeps_the_result_out() {
    let edits = Arc::new(AtomicUsize::new(0));
    let (count, armed) = (edits.clone(), Arc::new(AtomicBool::new(false)));
    let arm = armed.clone();
    let two = Two::new(
        PASS,
        false,
        |repo| single_slot(repo).0,
        move |root, cut, j| {
            if matches!(cut, Cut::BeforePoll)
                && armed.load(Ordering::SeqCst)
                && !j.engine().control().ready
                && count.fetch_add(1, Ordering::SeqCst) == 0
            {
                fs::write(root.join(X), FAIL).unwrap();
            }
        },
    );
    arm.store(true, Ordering::SeqCst);
    two.run(X);
    wait(|| edits.load(Ordering::SeqCst) > 0);
    wait(|| {
        let f = file(&two.here, X);
        assert!(f.known.is_none() || from(&f) == id(&two.peer), "{f:?}");
        f.current
    });
    let states = file(&two.here, X).known.unwrap().states;
    assert!(states.iter().any(|s| s.outcome == Outcome::Fail));
    two.end();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_result_of_another_content_lists_nothing() {
    let taken = Arc::new(AtomicUsize::new(0));
    let (count, armed) = (taken.clone(), Arc::new(AtomicBool::new(false)));
    let arm = armed.clone();
    let two = Two::new(
        PASS,
        false,
        |repo| single_slot(repo).0,
        move |_, cut, j| {
            if matches!(cut, Cut::BeforePoll)
                && armed.load(Ordering::SeqCst)
                && !j.engine().control().ready
            {
                count.fetch_add(1, Ordering::SeqCst);
            }
        },
    );
    fs::write(two.repo.root.join(X), format!("{}// other", PASS)).unwrap();
    arm.store(true, Ordering::SeqCst);
    two.run(X);
    // `Two` ends with a look, and 10 s of pause and 2 s of silence follow it.
    thread::sleep(Duration::from_secs(14));
    assert_eq!(taken.load(Ordering::SeqCst), 0);
    assert!(file(&two.here, X).known.is_none());
    two.end();
}

/// Its runners close after a moment longer than a result needs to come over.
fn resting(repo: &Repo) -> Owners {
    let capacity =
        squeal_scheduler::capacity::Capacity::new(1.try_into().unwrap(), 2.try_into().unwrap());
    let (scratch, writer) = (repo.scratch.clone(), repo.writer.clone());
    Owners::new(
        scratch,
        writer,
        capacity,
        temp(repo),
        Duration::from_secs(4),
    )
    .unwrap()
}

/// Its runners stay closed. The first answer after the rest has the result.
#[test]
#[ignore = "requires paired Node executables"]
fn a_worktree_at_rest_looks_when_something_wakes_it() {
    let two = Two::new(PASS, false, resting, |_, _, _| {});
    let rests = || two.here.last().is_ok_and(|o| o.quiet);
    wait(rests);
    two.run(X);
    for _ in 0..30 {
        thread::sleep(Duration::from_millis(100));
        assert!(rests());
        assert!(file(&two.here, X).known.is_none());
    }
    let files = two.here.refresh(true, end()).unwrap().detail.unwrap().files;
    assert!(files.iter().all(|f| f.current), "{files:?}");
    assert_eq!(two.runs_here(), 0);
    two.end();
}

/// 032-1018 answers a hook from the closed listing. That one lacks what came
/// since, so the hook brings it: for the next one, and without a command.
#[test]
#[ignore = "requires paired Node executables"]
fn a_hook_at_rest_brings_what_was_stored_since() {
    let two = Two::new(PASS, false, resting, |_, _, _| {});
    let rests = || two.here.last().is_ok_and(|o| o.quiet);
    wait(rests);
    two.run(X);
    // Both looks of one hook stand on the same listing.
    let first = two.here.publication(true, end()).unwrap();
    assert!(first.fresh);
    assert!(two.here.compare(&first, end(), false).unwrap());
    wait(|| file(&two.here, X).current);
    assert_eq!(from(&file(&two.here, X)), id(&two.repo.root));
    assert_eq!(two.runs_here(), 0);
    two.end();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_hook_at_rest_ends_it_for_nothing_else() {
    let two = Two::new(PASS, false, resting, |_, _, _| {});
    let rests = || two.here.last().is_ok_and(|o| o.quiet);
    wait(rests);
    // Nothing is stored, then a result for a content that is not here.
    for other in [false, true] {
        if other {
            fs::write(two.repo.root.join(X), format!("{PASS}// other")).unwrap();
            two.run(X);
        }
        assert!(two.here.publication(true, end()).unwrap().fresh);
        for _ in 0..15 {
            thread::sleep(Duration::from_millis(100));
            assert!(rests(), "other content: {other}");
        }
    }
    two.end();
}
