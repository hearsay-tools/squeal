mod commit;
mod no_install;
use crate::engine as fixture;
use fixture::*;

#[test]
fn selection_limits_precede_mailbox_admission() {
    use squeal_store::repos::TestFileRef;
    use std::{
        io::ErrorKind::{InvalidInput, TimedOut},
        time::Instant,
    };

    let repo = Repo::new();
    let pool = owners(&repo);
    let handle = pool.start(settings(&repo.root)).unwrap();
    // An expired deadline stops a valid request just after validation, without
    // depending on a particular inventory or attempting a run.
    let check = |files, ms| {
        handle
            .request(files, ms, Instant::now())
            .unwrap_err()
            .kind()
    };
    let file = TestFileRef::new("", "x");
    assert_eq!(check(vec![], 1), InvalidInput);
    assert_eq!(check(vec![file.clone(); 1024], 1), TimedOut);
    assert_eq!(check(vec![file.clone(); 1025], 1), InvalidInput);
    assert_eq!(check(vec![file.clone()], 0), InvalidInput);
    assert_eq!(check(vec![file.clone()], 120_000), TimedOut);
    assert_eq!(check(vec![file.clone()], 120_001), InvalidInput);

    let names = |extra: usize| {
        vec![
            file.clone(),
            TestFileRef::new("é", "x".repeat(256 * 1024 - 3 + extra)),
        ]
    };
    assert_eq!(check(names(0), 1), TimedOut);
    assert_eq!(check(names(1), 1), InvalidInput);
    for path in ["", "/x", "x/", "a//b", "a/./b", "a/../b", "a\0b"] {
        assert_eq!(check(vec![TestFileRef::new("", path)], 1), InvalidInput);
    }
    assert_eq!(check(vec![TestFileRef::new("p\0q", "x")], 1), InvalidInput);
    handle.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn selection_maxima_reach_the_registered_engine() {
    use squeal_store::repos::TestFileRef;
    let repo = Repo::live("import test from 'node:test';test('works',()=>{});", false);
    let pool = owners(&repo);
    let handle = pool.start(settings(&repo.root)).unwrap();
    handle.refresh(false, end()).unwrap();
    let files = vec![TestFileRef::new("app", "x.test.mjs"); 1024];
    handle.request(files, 120_000, end()).unwrap();
    wait(|| handle.status(true, end()).unwrap().detail.unwrap().files[0].current);
    assert!(!handle.retire(end()).unwrap().failed);
}

#[test]
fn no_replacement_until_retired_and_old_handle_cannot_stop_successor() {
    let repo = Repo::new();
    let owners = owners(&repo);
    let a = owners.start(settings(&repo.root)).unwrap();
    assert!(owners.start(settings(&repo.root)).is_err());
    a.retire(end()).unwrap();
    assert!(!a.temp().exists());
    let b = owners.start(settings(&repo.root)).unwrap();
    assert_ne!(a.incarnation(), b.incarnation());
    assert_ne!(a.temp(), b.temp());
    a.stop();
    assert!(a.status(false, end()).is_err());
    assert!(b.temp().exists());
    b.retire(end()).unwrap();
}

#[test]
fn failed_start_is_fenced_and_cleanup_never_follows_a_link() {
    use std::{
        fs,
        os::unix::fs::{MetadataExt, symlink},
    };
    let repo = Repo::new();
    let owners = owners(&repo);
    fs::write(repo.root.join("squeal.config.json"), "not JSON").unwrap();
    let bad = owners.start(settings(&repo.root)).unwrap();
    fixture::wait(|| bad.finished());
    assert!(bad.retire(end()).unwrap().failed);
    assert!(repo.writer.stats().fences >= 2);
    fs::remove_file(repo.root.join("squeal.config.json")).unwrap();
    let good = owners.start(settings(&repo.root)).unwrap();
    assert_eq!(good.temp().metadata().unwrap().mode() & 0o777, 0o700);
    symlink(&repo.root, good.temp().join("escape")).unwrap();
    assert!(!good.retire(end()).unwrap().cleanup_failed);
    assert!(repo.root.join("tracked").is_file());
}

#[test]
#[ignore = "requires paired Node executables"]
fn quiet_releases_hosts_but_request_and_refresh_wake_validation() {
    use squeal_store::repos::TestFileRef;
    let repo = Repo::live("import test from 'node:test';test('works',()=>{});", false);
    let owners = owners(&repo);
    let a = owners.start(settings(&repo.root)).unwrap();
    let first = a.refresh(true, end()).unwrap();
    assert!(first.observation.ready);
    assert!(!first.detail.unwrap().files[0].current);
    wait(|| a.last().unwrap().quiet);
    assert_eq!(a.last().unwrap().hosts, 0);
    assert!(a.status(false, end()).unwrap().detail.is_none());
    let files = vec![TestFileRef::new("app", "x.test.mjs")];
    assert!(
        a.request(files.clone(), 500, std::time::Instant::now())
            .is_err()
    );
    a.request(files, 500, end()).unwrap();
    wait(|| a.status(true, end()).unwrap().detail.unwrap().files[0].current);
    wait(|| a.last().unwrap().quiet);
    assert!(!a.status(true, end()).unwrap().detail.unwrap().files[0].current);
    let fresh = a.refresh(true, end()).unwrap();
    assert!(fresh.observation.ready && !fresh.observation.quiet);
    assert!(fresh.detail.unwrap().files[0].current);
    assert!(!a.retire(end()).unwrap().failed);
}

#[test]
fn unproven_fence_quarantines_the_slot_root_and_temp_until_pool_drop() {
    use squeal_daemon::registration::Owners;
    use squeal_scheduler::capacity::Capacity;
    use std::time::Duration;
    let repo = Repo::new();
    let foreign = Repo::new();
    let closed = foreign.writer.clone();
    let capacity = Capacity::new(1.try_into().unwrap(), 1.try_into().unwrap());
    let pool = Owners::new(
        repo.scratch.clone(),
        closed.clone(),
        capacity.clone(),
        temp(&repo),
        Duration::ZERO,
    )
    .unwrap();
    drop(foreign);
    assert!(closed.stats().closed);
    let a = pool.start(settings(&repo.root)).unwrap();
    wait(|| a.finished());
    assert!(a.retire(end()).is_err());
    assert!(a.retire(end()).is_err());
    assert!(pool.start(settings(&repo.root)).is_err());
    assert!(a.temp().exists());
    assert!(capacity.register().is_none());
    drop(pool);
    assert!(capacity.register().is_some());
}

#[test]
fn abandoned_cleanup_is_confined_to_one_private_child_and_bounded() {
    use squeal_daemon::registration::cleanup_abandoned;
    use std::{
        fs,
        os::unix::fs::{DirBuilderExt, symlink},
    };
    let repo = Repo::new();
    let parent = temp(&repo);
    let name = "registration-00112233445566778899aabbccddeeff";
    let dir = parent.join(name);
    for wrong in [
        ".",
        "..",
        "../repo",
        "registration-nothex",
        "registration-00112233445566778899aabbccddeeff/../repo",
    ] {
        assert!(cleanup_abandoned(&parent, wrong.as_ref()).is_err());
    }
    symlink(&repo.root, &dir).unwrap();
    assert!(cleanup_abandoned(&parent, name.as_ref()).is_err());
    fs::remove_file(&dir).unwrap();
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let deep = dir.join("sub/".repeat(18));
    fs::create_dir_all(&deep).unwrap();
    assert!(cleanup_abandoned(&parent, name.as_ref()).is_err());
    fs::remove_dir_all(dir.join("sub")).unwrap();
    symlink(&repo.root, dir.join("external")).unwrap();
    cleanup_abandoned(&parent, name.as_ref()).unwrap();
    assert!(!dir.exists());
    assert!(repo.root.join("tracked").is_file());
}

mod live;

mod crossings;
mod during_run;
mod evidence;
mod failed_runner;
mod far_failure;
mod moved_on;
mod other_runners;
mod own_earlier;
mod runner_notes;
mod second;
mod taken_over;
mod warm;

#[test]
fn owner_retirement_fences_every_queue_without_a_service_or_hook() {
    use squeal_daemon::{registration::Owners, writer::Writers};
    use squeal_scheduler::capacity::Capacity;
    use squeal_store::StoreKind;
    #[path = "../common/repo.rs"]
    mod seed;
    use std::os::unix::fs::DirBuilderExt;
    let tmp = seed::repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let scratch = squeal_daemon::scratch::Scratch::initialize(&root).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let dir = root.parent().unwrap().join("temp");
    std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let pool = Owners::new(
        scratch,
        writers.writer(StoreKind::Main),
        Capacity::new(1.try_into().unwrap(), 1.try_into().unwrap()),
        dir,
        std::time::Duration::from_secs(2),
    )
    .unwrap();
    for _ in 0..2 {
        let before = StoreKind::ALL.map(|k| writers.writer(k).stats().fences);
        let h = pool.start(settings(&root)).unwrap();
        h.retire(end()).unwrap();
        for (kind, n) in StoreKind::ALL.into_iter().zip(before) {
            assert!(writers.writer(kind).stats().fences > n, "{kind:?}");
        }
    }
}
mod analysis;
mod coverage;
