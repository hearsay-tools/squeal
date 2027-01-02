//! 032-1034. While a whole project runs, the scores of all files are not judged
//! again after each run: the runs that end during one pass share the next.
use super::*;
use squeal_daemon::{
    registration::Owners,
    writer::{Job, Priority},
};
use squeal_scheduler::capacity::Capacity;
use std::{sync::mpsc, time::Duration};

/// The write lane of the scores is busy from now until the sender is gone.
fn occupied(repo: &Repo) -> mpsc::Sender<()> {
    let (send, held) = mpsc::channel::<()>();
    let (began, begins) = mpsc::channel();
    let job = Job::new("busy", Priority::Edit, move |_| {
        let _ = began.send(());
        let _ = held.recv();
        Ok(())
    });
    drop(repo.writer.code().unwrap().submit(job).unwrap());
    begins.recv_timeout(Duration::from_secs(10)).unwrap();
    send
}

/// Ten files that wait for `../go`, one of them for `../last` instead, on two slots.
/// The scores were judged once. Then their write lane is busy and a new source
/// has to be saved there, so nine files run while that pass cannot end, however
/// long they take. One that only follows a run would end: the records of the
/// runs wait for the same lane, and without them it has nothing to save.
struct Pass {
    // First, or a failed test waits for the busy lane without end.
    busy: mpsc::Sender<()>,
    before: u64,
    h: Handle,
    _pool: Owners,
    repo: Repo,
}
fn during_a_pass(fails: &str) -> Pass {
    let repo = joined::node_tests(10);
    for i in 0..10 {
        let name = if i == 0 { "a" } else { &format!("n{i}") };
        let path = repo.root.join(format!("{name}.check.mjs"));
        let text = fs::read_to_string(&path).unwrap();
        let until = if i == 9 { "last" } else { "go" };
        let gate = format!(
            "import {{existsSync as is}} from 'node:fs';
             while(!is('../{until}')) await new Promise((r)=>setTimeout(r,10));"
        );
        let end = if name == fails {
            "throw Error('no');"
        } else {
            ""
        };
        fs::write(path, format!("{gate}\n{text}\n{end}")).unwrap();
    }
    let slots = Capacity::new(2.try_into().unwrap(), 2.try_into().unwrap());
    let quiet = Duration::from_secs(30);
    let (scratch, writer) = (repo.scratch.clone(), repo.writer.clone());
    let pool = Owners::new(scratch, writer, slots, temp(&repo), quiet).unwrap();
    let h = pool.start(settings(&repo.root)).unwrap();
    wait(|| h.last().is_ok_and(|o| o.analysis[0].revision == Some(0)));
    let first = h.last().unwrap().coverage.passes;
    let busy = occupied(&repo);
    fs::write(repo.root.join("other.js"), "export const other = () => 1;").unwrap();
    wait(|| h.last().unwrap().coverage.passes > first);
    fs::write(repo.root.with_file_name("go"), "").unwrap();
    let mut pass = Pass {
        busy,
        before: 0,
        h,
        _pool: pool,
        repo,
    };
    pass.ran(1);
    pass.before = pass.passes();
    pass
}
impl Pass {
    fn passes(&self) -> u64 {
        self.h.last().unwrap().coverage.passes - self.before
    }
    /// What it was given last has no answer yet.
    fn held(&self) -> bool {
        self.h.last().unwrap().analysis[0].revision.is_none()
    }
    fn ran(&self, files: i64) {
        let sql = "SELECT count(DISTINCT test_files) FROM runs WHERE ended_at IS NOT NULL";
        wait(|| {
            self.repo
                .read(|tx| tx.query_row(sql, [], |r| r.get::<_, i64>(0)))
                >= files
        });
    }
    /// Nothing is left out: the function that no test calls is told in the end.
    fn ends(self) {
        drop(self.busy);
        fs::write(self.repo.root.with_file_name("last"), "").unwrap();
        wait(|| {
            let o = self.h.last().unwrap();
            let p = o.analysis[0];
            !o.running && !o.coverage.pending && !p.pending && p.measures == Some([0, 1, 0])
        });
        assert!(!self.h.retire(end()).unwrap().failed);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_runs_that_end_during_a_pass_of_the_scores_share_the_next_pass() {
    let pass = during_a_pass("");
    pass.ran(9);
    assert_eq!((pass.passes(), pass.held()), (0, true));
    // Somebody asks, so what waits for that pass takes its place at once.
    pass.h.refresh(false, end()).unwrap();
    wait(|| pass.passes() > 0);
    pass.ends();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_failure_does_not_wait_for_a_pass_of_the_scores() {
    let pass = during_a_pass("n8");
    pass.ran(9);
    wait(|| pass.passes() > 0);
    pass.ends();
}

/// 032-1305. All worktrees hear of each record. One whose tests have other keys
/// judges nothing again for it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_record_of_another_worktree_is_no_pass_where_no_test_has_its_key() {
    let repo = joined::node_tests(3);
    crate::common::git(&repo.root, &["add", "."]);
    crate::common::git(&repo.root, &["commit", "-qm", "tests"]);
    let peer = repo.linked();
    let (pool, _) = single_slot(&repo);
    let mut s = settings(&repo.root);
    let a = pool.start(s.clone()).unwrap();
    let judged = |h: &Handle, revision| {
        wait(|| {
            h.last().is_ok_and(|o| {
                let p = o.analysis[0];
                !o.running && !o.coverage.pending && p.revision == Some(revision) && !p.pending
            })
        });
    };
    judged(&a, 0);
    s.root = peer;
    let b = pool.start(s).unwrap();
    let files = b.refresh(true, end()).unwrap().detail.unwrap().files;
    assert!(files.len() == 3 && files.iter().all(|f| f.current));
    judged(&b, 0);
    let (saves, passes) = (
        a.last().unwrap().coverage.commits,
        b.last().unwrap().coverage.passes,
    );
    let edited = repo.root.join("n1.check.mjs");
    let text = fs::read_to_string(&edited).unwrap();
    fs::write(edited, format!("{text}\n// newer")).unwrap();
    wait(|| a.last().unwrap().coverage.commits > saves);
    judged(&a, 1);
    // The other one hears of the commit in the same moment.
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(b.last().unwrap().coverage.passes, passes);
    for h in [a, b] {
        assert!(!h.retire(end()).unwrap().failed);
    }
}
