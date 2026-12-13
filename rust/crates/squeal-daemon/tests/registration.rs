#[path = "registration/fixture.rs"]
mod fixture;
use fixture::*;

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
