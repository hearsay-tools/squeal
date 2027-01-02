use super::*;
use crate::late::beside_edit;

/// The looks at the disk that found nothing new. macOS can tell of an edit after
/// a read that has it already: the engine looks once more, and says "ask again"
/// until the store has that look.
#[derive(Default)]
struct Looks {
    made: std::sync::atomic::AtomicUsize,
    /// How many before the last answer.
    answered: std::sync::atomic::AtomicUsize,
}
impl Looks {
    fn cut(&self, cut: &Cut, j: &Journal) {
        use squeal_engine::assembly::Write;
        let e = j.engine();
        match cut {
            Cut::BeforePoll
                if matches!(e.pending(), Some((_, Write::Revision(_))))
                    && !e.pending_pass_changed() =>
            {
                self.made.fetch_add(1, Ordering::SeqCst);
            }
            Cut::Fresh => {
                let made = self.made.load(Ordering::SeqCst);
                self.answered.store(made, Ordering::SeqCst);
            }
            _ => (),
        }
    }
}

/// Confirms the proof of a read beside an edit, the last one of its test. macOS
/// can tell of that edit only after the read. The engine has then withdrawn the
/// proof, or was busy with a look, and the next proof is confirmed. Both saw the
/// same disk: a first one with a wrong key or wrong inputs fails, and so does a
/// refusal without a withdrawal or such a look.
#[track_caller]
fn stands(h: &Handle, looks: &Looks, mut proof: evidence::Evidence, edit_launch: bool) {
    let by = end();
    loop {
        let answered = looks.answered.load(Ordering::SeqCst);
        let refused = h.compare(&proof, end(), edit_launch);
        match &refused {
            Ok(true) => return,
            Err(e) if e.kind() != io::ErrorKind::WouldBlock => panic!("{e:?}"),
            _ => assert!(
                cfg!(target_os = "macos") && Instant::now() < by,
                "not confirmed: {refused:?}, {proof:?}"
            ),
        }
        let next = beside_edit(|| h.fresh(end()));
        assert_eq!(inputs(&proof), inputs(&next), "the first proof was wrong");
        let looked = refused.is_err() && looks.made.load(Ordering::SeqCst) > answered;
        let withdrawn = next.withdrawals > proof.withdrawals;
        assert!(withdrawn || looked, "nothing moved: {refused:?}");
        eprintln!("told after the read, withdrawn {withdrawn}: the next proof");
        proof = next;
    }
}
fn inputs(proof: &evidence::Evidence) -> Vec<(&str, Option<&str>, &evidence::Closure)> {
    let files = proof.files.iter();
    files
        .map(|f| (f.path.as_str(), f.verified_key(), &f.closure))
        .collect()
}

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

/// 032-525: an agent's batches keep arriving during a listing. Each used to
/// start it again, so a large worktree never got an inventory or a run.
#[test]
#[ignore = "requires paired Node executables"]
fn hooks_and_status_that_keep_coming_do_not_restart_a_listing() {
    const FILES: usize = 400;
    let repo = Repo::live(fixture::journal::PASS, false);
    for n in 0..FILES {
        fs::write(
            repo.root.join(format!("wide{n}.test.mjs")),
            fixture::journal::PASS,
        )
        .unwrap();
    }
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    // Each call gives up long before the listing can finish.
    let short = || Instant::now() + Duration::from_millis(15);
    let by = Instant::now() + Duration::from_secs(20);
    while !h.last().is_ok_and(|o| o.ready && o.files > FILES) {
        assert!(Instant::now() < by, "never listed");
        let _ = h.fresh(short());
        let _ = h.refresh(false, short());
    }
    let proof = beside_edit(|| h.fresh(end()));
    assert!(proof.fresh && proof.files.len() > FILES);
    assert!(!h.retire(end()).unwrap().failed);
}

/// A project of `files` test files whose first keys fail: one file they read
/// changes after the pass that closes the listing, and is as it was before the
/// next pass. Once is an edit like any other (032-550). The second time at the
/// same revision the step fails, and the flag tells that it did.
///
/// It edits until a step fails. So the news of one edit must not come during the
/// next: a look then finds that one in time, no step fails, and this edits again,
/// without end. FSEvents is that late once a listing takes less than the news
/// (032-1366). It edits by a second name of the file, outside the worktree, as the
/// engine hears of a file with two names at once on both systems.
fn failing_first_keys(
    repo: &Repo,
    files: usize,
) -> (
    Arc<std::sync::atomic::AtomicBool>,
    impl Fn(Cut, &mut Journal) + Send + Sync + 'static,
) {
    for n in 1..files {
        let path = repo.root.join(format!("wide{n}.test.mjs"));
        fs::write(path, fixture::journal::PASS).unwrap();
    }
    let source = repo.root.join("wide.mjs");
    const WIDE: &str = "export {};\n";
    fs::write(&source, WIDE).unwrap();
    let twin = repo.root.with_file_name("wide-twin.mjs");
    fs::hard_link(&source, &twin).unwrap();
    let moved = std::sync::atomic::AtomicBool::new(false);
    let imports = format!("import './wide.mjs';\n{}", fixture::journal::PASS);
    fs::write(repo.root.join("wide0.test.mjs"), imports).unwrap();
    let failed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = failed.clone();
    let writing = std::sync::atomic::AtomicBool::new(false);
    let edits = std::sync::atomic::AtomicUsize::new(0);
    let probe = move |cut, j: &mut Journal| {
        let e = j.engine();
        if matches!(cut, Cut::BeforePoll) && moved.swap(false, Ordering::SeqCst) {
            fs::write(&twin, WIDE).unwrap();
        }
        if !matches!(cut, Cut::Published) || seen.load(Ordering::SeqCst) {
            return;
        }
        if e.control().problem.is_some() {
            seen.store(true, Ordering::SeqCst);
            return;
        }
        // Every file is listed and a pass is stored: the keys come next. The
        // first keys only name the files, so one edit is not enough.
        let pending = e.pending().is_some();
        if writing.swap(pending, Ordering::SeqCst)
            && !pending
            && !e.control().ready
            && e.discovered_closures() > files
        {
            let n = edits.fetch_add(1, Ordering::SeqCst);
            fs::write(&twin, format!("export {{}}; // {n}\n")).unwrap();
            moved.store(true, Ordering::SeqCst);
        }
    };
    (failed, probe)
}

/// 032-546: bytes that move while the engine computes keys can fail that step,
/// and it lists again. Until then each batch started that listing again as well.
#[test]
#[ignore = "requires paired Node executables"]
fn hooks_that_keep_coming_do_not_restart_a_listing_after_a_failed_step() {
    const FILES: usize = 400;
    let repo = Repo::live(fixture::journal::PASS, false);
    let (mut pool, _) = single_slot(&repo);
    let (failed, probe) = failing_first_keys(&repo, FILES);
    install(&mut pool, probe);
    let h = pool.start(settings(&repo.root)).unwrap();
    let by = Instant::now() + Duration::from_secs(20);
    while !h.last().is_ok_and(|o| o.ready && o.files > FILES) {
        let failed = failed.load(Ordering::SeqCst);
        assert!(Instant::now() < by, "never listed; a step failed: {failed}");
        let _ = h.fresh(Instant::now() + Duration::from_millis(15));
    }
    assert!(failed.load(Ordering::SeqCst), "no step failed");
    assert!(beside_edit(|| h.fresh(end())).fresh);
    assert!(!h.retire(end()).unwrap().failed);
}

/// The listing that follows a failed step can have started before an edit. A
/// reader that joins it still gets an answer that holds that edit.
#[test]
#[ignore = "requires paired Node executables"]
fn a_listing_joined_after_a_failed_step_is_still_compared_with_disk() {
    let repo = Repo::live(fixture::journal::PASS, false);
    let (mut pool, _) = single_slot(&repo);
    let (failed, probe) = failing_first_keys(&repo, 1);
    let (pause, release) = gate();
    let (signal, rx) = mpsc::channel();
    let first = std::sync::atomic::AtomicBool::new(true);
    let looks = Arc::new(Looks::default());
    let seen = looks.clone();
    install(&mut pool, move |cut, j| {
        seen.cut(&cut, j);
        // The closing pass is over and its inventory is on the way to the store.
        let e = j.engine();
        let publishing = matches!(
            e.pending(),
            Some((_, squeal_engine::assembly::Write::Inventory(_)))
        );
        if matches!(cut, Cut::BeforePoll) && publishing && first.swap(false, Ordering::SeqCst) {
            let after = e.control().problem.is_some();
            signal.send((e.control().revision, after)).unwrap();
            pause();
        }
        probe(cut, j);
    });
    let h = pool.start(settings(&repo.root)).unwrap();
    let (listed, after) = rx.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(after && failed.load(Ordering::SeqCst), "no step failed");
    let reader = h.clone();
    let read = thread::spawn(move || beside_edit(|| reader.fresh(end())));
    fs::write(repo.root.join("wide.mjs"), "export {}; // last\n").unwrap();
    release.send(()).unwrap();
    let proof = read.join().unwrap();
    assert!(proof.fresh && proof.revision > listed, "{proof:?}");
    // The edit was read: at most its own run has started since.
    stands(&h, &looks, proof, true);
    assert!(!h.retire(end()).unwrap().failed);
}

/// Joining is not trusting: an edit after the listing's own last disk pass,
/// before the call, must be in the answer.
#[test]
#[ignore = "requires paired Node executables"]
fn a_joined_listing_is_still_compared_with_disk() {
    let repo = Repo::live(fixture::journal::PASS, false);
    let (mut pool, _) = single_slot(&repo);
    let (pause, release) = gate();
    let (signal, rx) = mpsc::channel();
    let first = std::sync::atomic::AtomicBool::new(true);
    let looks = Arc::new(Looks::default());
    let seen = looks.clone();
    install(&mut pool, move |cut, j| {
        seen.cut(&cut, j);
        // The closing pass is over and its inventory is on the way to the store.
        let publishing = matches!(
            j.engine().pending(),
            Some((_, squeal_engine::assembly::Write::Inventory(_)))
        );
        if matches!(cut, Cut::BeforePoll) && publishing && first.swap(false, Ordering::SeqCst) {
            signal.send(j.engine().control().revision).unwrap();
            pause();
        }
    });
    let h = pool.start(settings(&repo.root)).unwrap();
    let listed = rx.recv_timeout(Duration::from_secs(10)).unwrap();
    let reader = h.clone();
    let read = thread::spawn(move || beside_edit(|| reader.fresh(end())));
    fs::write(repo.root.join("tracked"), "after the closing pass").unwrap();
    release.send(()).unwrap();
    let proof = read.join().unwrap();
    assert!(proof.fresh && proof.revision > listed, "{proof:?}");
    stands(&h, &looks, proof, false);
    assert!(!h.retire(end()).unwrap().failed);
}

/// A lookup-only worktree on a slow lane: one listing and no run after it.
fn slow_listing() -> (Repo, Settings) {
    let (repo, s) = remote_fixture::fixture("not-run", false, "off");
    let config = s.home.join("repo/squeal.config.json");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(
        config,
        text.replace("lookup-then-run-missing", "lookup-only"),
    )
    .unwrap();
    let peer = squeal_json::object! {"files"=>squeal_json::array!["x.test.mjs","y.test.mjs"],"trace"=>true,"slowMs"=>400};
    fs::write(s.home.join("peer.json"), squeal_json::to_string(&peer)).unwrap();
    // A changed file wakes a dormant lane at the start.
    crate::common::git(&repo.root, &["add", "-A"]);
    crate::common::git(&repo.root, &["commit", "-qm", "listed files"]);
    (repo, s)
}
fn asked(calls: &std::path::Path, call: &str) -> usize {
    let calls = fs::read_to_string(calls).unwrap_or_default();
    calls.lines().filter(|l| l.ends_with(call)).count()
}

/// 032-525: a batch during a routed listing used to be refused at once.
#[test]
#[ignore = "requires paired Node executables"]
fn a_hook_waits_for_a_routed_listing_under_way() {
    let (repo, s) = slow_listing();
    let calls = s.home.join("calls");
    let (owners, _) = single_slot(&repo);
    let h = owners.start(s).unwrap();
    wait(|| asked(&calls, "there closure") > 0);
    assert!(!h.last().is_ok_and(|o| o.ready));
    let proof = h.fresh(end()).unwrap();
    assert!(proof.fresh && proof.files.len() == 2, "{proof:?}");
    assert!(h.confirm(&proof, end()).unwrap());
    assert_eq!(asked(&calls, "there testFiles"), 1);
    assert!(!h.retire(end()).unwrap().failed);
}

/// 003-52: the listing a hook has joined may fail. No other runner is left,
/// so the hook is refused and a refresh ends, both long before their deadline.
#[test]
#[ignore = "requires paired Node executables"]
fn a_joined_routed_listing_that_fails_releases_its_readers() {
    let (repo, s) = slow_listing();
    let (calls, broken) = (s.home.join("calls"), s.home.join("fail-walk"));
    let (owners, _) = single_slot(&repo);
    let h = owners.start(s).unwrap();
    wait(|| asked(&calls, "there closure") > 0);
    fs::write(&broken, "").unwrap();
    let start = Instant::now();
    let error = h.fresh(end()).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
    let seen = h.projected_refresh(false, end()).unwrap().observation;
    assert!(!seen.ready && seen.failed_runners == 1, "{seen:?}");
    assert!(start.elapsed() < Duration::from_secs(8));
    let recorded = |tx: &rusqlite::Transaction<'_>| {
        tx.query_row(
            "SELECT count(*) FROM meta WHERE key LIKE 'failed-runners.%'",
            [],
            |r| r.get::<_, i64>(0),
        )
    };
    assert_eq!(repo.read(recorded), 1);
    fs::remove_file(broken).unwrap();
    wait(|| h.fresh(end()).is_ok_and(|p| p.fresh && p.files.len() == 2));
    assert_eq!(repo.read(recorded), 0);
    assert!(!h.retire(end()).unwrap().failed);
}

/// Waiting for a dormant lane could take forever: it lists only once woken.
#[test]
#[ignore = "requires paired Node executables"]
fn a_hook_does_not_wait_for_a_dormant_lane() {
    let (repo, s) = slow_listing();
    let pools = s.home.join(".config/squeal/pools.json");
    let text = fs::read_to_string(&pools).unwrap();
    let asleep = r#""start":"on-demand","listWhenDormant":false"#;
    assert!(text.contains(r#""start":"eager""#));
    fs::write(pools, text.replace(r#""start":"eager""#, asleep)).unwrap();
    let calls = s.home.join("calls");
    let (owners, _) = single_slot(&repo);
    let h = owners.start(s).unwrap();
    wait(|| h.last().is_ok());
    let error = h.fresh(end()).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
    assert_eq!(asked(&calls, "there testFiles"), 0);
    assert!(!h.retire(end()).unwrap().failed);
}

/// Readers that give up early must not start the routed walk again.
#[test]
#[ignore = "requires paired Node executables"]
fn hooks_and_status_do_not_restart_a_routed_listing() {
    let (repo, s) = slow_listing();
    let calls = s.home.join("calls");
    let (owners, _) = single_slot(&repo);
    let h = owners.start(s).unwrap();
    let short = || Instant::now() + Duration::from_millis(15);
    let by = Instant::now() + Duration::from_secs(20);
    while !h.last().is_ok_and(|o| o.ready && o.files == 2) {
        assert!(Instant::now() < by, "never listed");
        let _ = h.fresh(short());
        let _ = h.refresh(false, short());
    }
    assert_eq!(asked(&calls, "there testFiles"), 1);
    assert!(!h.retire(end()).unwrap().failed);
}

#[cfg(feature = "daemon-allocator")]
#[test]
#[ignore = "requires paired Node executables"]
fn commit_sync_does_not_hold_refresh_or_fresh_for_git() {
    use crate::common::git;
    use std::os::unix::fs::PermissionsExt;
    let repo = Repo::live(fixture::journal::PASS, false);
    let home = repo.root.parent().unwrap();
    let pool = owners(&repo);
    let mut setup = settings(&repo.root);
    setup.git = home.join("git");
    fs::write(
        &setup.git,
        r#"#!/bin/sh
if [ "$1" = ls-tree ] && [ "$4" = --full-tree ]; then
    : > ../entered
    n=0
    while [ ! -f ../resume ] && [ "$n" -lt 250 ]; do /bin/sleep .02; n=$((n+1)); done
fi
exec /usr/bin/git "$@"
"#,
    )
    .unwrap();
    fs::set_permissions(&setup.git, fs::Permissions::from_mode(0o700)).unwrap();
    let owner = pool.start(setup).unwrap();
    owner.refresh(false, end()).unwrap();
    git(&repo.root, &["commit", "--allow-empty", "-qm", "move"]);
    let hook = owner.clone();
    let sync = thread::spawn(move || hook.sync_on_head_move(end()));
    wait(|| home.join("entered").exists());
    let by = Instant::now() + Duration::from_secs(2);
    assert!(owner.refresh(true, by).unwrap().observation.ready);
    assert!(owner.fresh(by).unwrap().fresh);
    sync.join().unwrap();
    fs::write(home.join("resume"), "").unwrap();
    owner.retire(end()).unwrap();
}
