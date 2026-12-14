use super::*;

#[test]
#[ignore = "requires paired Node executables"]
fn unobserved_edit_during_acquisition_is_not_a_proof() {
    let repo = Repo::live(RED, true);
    let (pool, _) = single_slot(&repo);
    let s = gated(&repo);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| {
        h.last()
            .is_ok_and(|o| o.ready && !o.running && o.notifications > 0)
    });
    let before = owner.published(end()).unwrap().unwrap();
    let gate = s.home.join("git.block");
    fs::write(&gate, "").unwrap();
    std::thread::scope(|scope| {
        let checking = scope.spawn(|| owner.published(end()));
        wait(|| s.home.join("git.started").exists() || checking.is_finished());
        assert!(!checking.is_finished());
        // The owner drained the watcher before entering git. No further drain
        // can see this same-size, same-mtime edit before returning the cut.
        let file = repo.root.join("x.test.mjs");
        let mtime = file.metadata().unwrap().modified().unwrap();
        fs::write(&file, RED.replace("red", "bad")).unwrap();
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(mtime)
            .unwrap();
        assert_eq!(mtime, file.metadata().unwrap().modified().unwrap());
        fs::remove_file(gate).unwrap();
        assert!(checking.join().unwrap().unwrap().is_none());
    });
    let after = owner.fresh(end()).unwrap();
    assert_ne!(
        before.evidence().files[0].key,
        after.evidence().files[0].key
    );
    assert!(after.evidence().withdrawals > before.evidence().withdrawals);
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn ignored_listing_changed_after_projection_refuses_before_return() {
    let repo = Repo::live(RED, true);
    fs::write(repo.root.join(".gitignore"), "node_modules/\nother/*\n").unwrap();
    let dir = repo.root.join("other");
    fs::create_dir(&dir).unwrap();
    write(&repo, |tx, _| {
        tx.execute(
            "INSERT INTO meta(key,value) VALUES ('observed.app',?)",
            [r#"{"x.test.mjs":["other/"]}"#],
        )
    });
    let (pool, _) = single_slot(&repo);
    let s = gated(&repo);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| {
        h.last()
            .is_ok_and(|o| o.ready && !o.running && o.notifications > 0)
    });
    let pin = consumer(&repo);
    let cut = owner.published(end()).unwrap().unwrap();
    let gate = s.home.join("git.block");
    fs::write(&gate, "").unwrap();
    let projected = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|scope| {
        let checking = scope.spawn(|| {
            cut.project(&pin, 200, None, live(&h), |_, i| {
                assert!(i.evidence.files[0].current);
                projected.store(true, std::sync::atomic::Ordering::Release);
                Ok(())
            })
            .map(drop)
        });
        wait(|| s.home.join("git.started").exists() || checking.is_finished());
        assert!(projected.load(std::sync::atomic::Ordering::Acquire));
        assert!(!checking.is_finished());
        fs::write(dir.join("entry"), "new").unwrap();
        fs::remove_file(gate).unwrap();
        assert_eq!(
            checking.join().unwrap().unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
    });
    let after = owner.fresh(end()).unwrap();
    assert_eq!(cut.evidence().revision, after.evidence().revision);
    assert_ne!(cut.evidence().files[0].key, after.evidence().files[0].key);
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn replacement_peer_growth_during_disk_check_refuses_before_reply() {
    let repo = Repo::live(RED, false);
    let peer = repo.linked();
    fs::write(
        peer.join("x.test.mjs"),
        r#"import test from 'node:test';
        import path from 'node:path';
        test('loads',async()=>{await import('./'+path.basename(process.cwd())+'.mjs')});"#,
    )
    .unwrap();
    let (pool, _) = single_slot(&repo);
    let s = gated(&repo);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| h.last().is_ok_and(|o| o.ready));
    h.request(vec![TestFileRef::new("app", "x.test.mjs")], 5000, end())
        .unwrap();
    wait(|| {
        h.last()
            .is_ok_and(|o| o.ready && !o.running && o.notifications > 0)
    });
    let first = pool.start(settings(&peer)).unwrap();
    first.evidence(end()).unwrap();
    first.retire(end()).unwrap();
    let replacement = pool.start(settings(&peer)).unwrap();
    replacement.evidence(end()).unwrap();
    let pin = consumer(&repo);
    let cut = owner.published(end()).unwrap().unwrap();
    let (_, guard) = cut
        .project(&pin, 200, None, live(&h), |_, i| {
            assert!(i.evidence.files[0].current);
            Ok(())
        })
        .unwrap();
    let gate = s.home.join("git.block");
    fs::write(&gate, "").unwrap();
    std::thread::scope(|scope| {
        let checking = scope.spawn(|| owner.published(end()));
        wait(|| s.home.join("git.started").exists() || checking.is_finished());
        assert!(!checking.is_finished());
        replacement
            .request(vec![TestFileRef::new("app", "x.test.mjs")], 5000, end())
            .unwrap();
        wait(|| repo.read(daemon::inventory::stamp) > cut.evidence().growth.unwrap());
        assert!(!repo.read(|tx| guard.revalidate(tx)));
        fs::remove_file(gate).unwrap();
        assert!(checking.join().unwrap().unwrap().is_none());
    });
    assert!(guard.recheck(&owner).is_err());
    replacement.retire(end()).unwrap();
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn first_stop_rechecks_an_unobserved_edit_before_submitting_main() {
    use daemon::{hook_read::FirstRequest, launch::ServerGuard};
    let repo = Repo::live(RED, true);
    let _guard = ServerGuard::acquire(&repo.scratch).unwrap();
    let (pool, _) = single_slot(&repo);
    let s = gated(&repo);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| {
        h.last()
            .is_ok_and(|o| o.ready && !o.running && o.notifications > 0)
    });
    let id = squeal_keys::files::worktree_id(repo.root.to_str().unwrap());
    let key = consumers::Key::new(&id, "first", "main").unwrap();
    let command = "sq".into();
    let req = FirstRequest {
        key: &key,
        harness: Harness::ClaudeCode,
        process: None,
        command: &command,
        at: 200,
        end: end(),
    };
    let plan = req.fresh(&owner, || Ok(live(&h))).unwrap();
    let gate = s.home.join("git.block");
    fs::write(&gate, "").unwrap();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            wait(|| s.home.join("git.started").exists());
            // The watcher was drained before Git. Only the disk comparison
            // can catch this edit before the confirmation returns.
            let file = repo.root.join("x.test.mjs");
            let mtime = file.metadata().unwrap().modified().unwrap();
            fs::write(&file, RED.replace("red", "bad")).unwrap();
            fs::File::options()
                .write(true)
                .open(&file)
                .unwrap()
                .set_modified(mtime)
                .unwrap();
            fs::remove_file(&gate).unwrap();
        });
        let error = plan
            .recheck(201, || panic!("accepted changed cut"))
            .err()
            .unwrap();
        assert_eq!(error.kind(), ErrorKind::WouldBlock);
    });
    assert!(repo.read(|tx| key.resolve(tx)).is_none());
    h.retire(end()).unwrap();
}
