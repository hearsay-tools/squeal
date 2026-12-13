//! Queue Fresh immediately before the owner submits the terminal results.
//! The first journal poll submits only. Fresh therefore reaches control with
//! that exact batch pending, regardless of how quickly SQLite commits.
use super::*;
use std::io::ErrorKind;

fn terminal(repo: &Repo, fault: impl FnOnce(&Handle)) -> (Handle, io::Result<evidence::Evidence>) {
    let (mut pool, _) = single_slot(repo);
    let (pause, release) = gate();
    let (signal, rx) = mpsc::channel();
    let first = std::sync::atomic::AtomicBool::new(true);
    install(&mut pool, move |cut, j| {
        if matches!(cut, Cut::BeforePoll)
            && j.engine().pending_run().is_some()
            && first.swap(false, Ordering::SeqCst)
        {
            signal.send(()).unwrap();
            pause();
        }
    });
    let h = pool.start(settings(&repo.root)).unwrap();
    wait(|| h.temp().join("starts").exists());
    fs::write(h.temp().join("go"), "").unwrap();
    rx.recv_timeout(Duration::from_secs(10)).unwrap();
    fault(&h);
    AFTER_FRESH_SENT.set(Some(Box::new(move || release.send(()).unwrap())));
    let result = h.fresh(end());
    (h, result)
}

#[test]
#[ignore = "requires paired Node executables"]
fn acknowledged_result_is_fresh_and_pinned() {
    let repo = Repo::live(BLOCK, true);
    let (h, result) = terminal(&repo, |_| {});
    let proof = result.unwrap();
    assert!(proof.fresh && proof.files[0].current);
    let last = h.last().unwrap();
    assert!(last.ready && !last.running && !last.pending && last.notifications == 1);
    assert!(h.confirm(&proof, end()).unwrap());
    repo.fault_db()
        .execute(
            "UPDATE meta SET value=lower(hex(randomblob(16)))||substr(value,33)
         WHERE key='dev.ledger.'||?||'.stamp'",
            [layout::worktree_id_for(&repo.root).unwrap()],
        )
        .unwrap();
    assert!(!h.confirm(&proof, end()).unwrap());
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables"]
fn change_after_result_capture_refuses_the_cut() {
    let repo = Repo::live(BLOCK, true);
    let (h, result) = terminal(&repo, |_| {
        fs::write(repo.root.join("x.test.mjs"), "changed").unwrap();
    });
    assert_eq!(result.unwrap_err().kind(), ErrorKind::WouldBlock);
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables"]
fn conflicting_run_fails_the_journal_and_never_replies_fresh() {
    let repo = Repo::live(BLOCK, true);
    let (h, result) = terminal(&repo, |h| {
        repo.fault_db()
            .execute(
                "INSERT INTO runs (id,worktree_id,revision,test_files,log_dir,started_at)
             VALUES (?,?,1,'[]','logs',0)",
                [
                    format!("{}-1", h.incarnation()),
                    layout::worktree_id_for(&repo.root).unwrap(),
                ],
            )
            .unwrap();
    });
    assert_eq!(result.unwrap_err().kind(), ErrorKind::BrokenPipe);
    assert!(h.retire(end()).unwrap().failed);
    assert_eq!(repo.writer.stats().failures, 1);
}
