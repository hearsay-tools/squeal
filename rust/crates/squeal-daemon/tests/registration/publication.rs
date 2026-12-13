use super::*;

#[test]
#[ignore = "requires paired Node executables"]
fn fresh_success_cannot_outrun_its_ready_observation() {
    let repo = Repo::live("import test from 'node:test';test('works',()=>{});", false);
    let (mut pool, _) = single_slot(&repo);
    let (pause, release) = gate();
    let (signal, rx) = mpsc::channel();
    let first = std::sync::atomic::AtomicBool::new(true);
    install(&mut pool, move |cut, _| match cut {
        Cut::BeforePoll if first.swap(false, Ordering::SeqCst) => {
            signal.send(()).unwrap();
            pause();
        }
        // No idle processing, end-of-loop publication or next step yet.
        Cut::Replied => {
            signal.send(()).unwrap();
            pause();
        }
        _ => (),
    });
    let h = pool.start(settings(&repo.root)).unwrap();
    let paused = || rx.recv_timeout(Duration::from_secs(10)).unwrap();
    paused();
    assert_eq!(h.last().unwrap_err().kind(), io::ErrorKind::WouldBlock);
    release.send(()).unwrap();

    let check = |proof: &evidence::Evidence| {
        paused();
        let last = h.last().unwrap();
        assert!(proof.fresh && proof.ready && !proof.quiet);
        assert!(last.ready && !last.quiet, "{last:?}");
        assert_eq!(last.revision, proof.revision);
        assert_eq!(last.files, proof.files.len());
        last
    };
    let proof = h.fresh(end()).unwrap();
    check(&proof);
    release.send(()).unwrap();
    let inspection = h.hook_status(end()).unwrap();
    assert!(!inspection.fresh && inspection.growth.is_none());
    let proof = h.evidence(end()).unwrap();
    check(&proof);
    release.send(()).unwrap();
    let writes = repo.writer.stats().submitted;
    let before = pool.0.now();
    assert!(h.confirm(&proof, end()).unwrap());
    assert!(check(&proof).at_ms >= before);
    assert_eq!(repo.writer.stats().submitted, writes);

    // The publication describes the checked cut, not subsequent disk edits.
    fs::write(repo.root.join("tracked"), "changed").unwrap();
    release.send(()).unwrap();
    assert!(!h.recheck(&proof, end()).unwrap());
    paused();
    let moved = h.last().unwrap();
    assert!(moved.ready && moved.revision > proof.revision, "{moved:?}");
    release.send(()).unwrap();
    assert!(!h.retire(end()).unwrap().failed);
}
