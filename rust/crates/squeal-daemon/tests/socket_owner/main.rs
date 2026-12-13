//! Keep this target to one test. A parallel fixture can fork with the listener
//! open. Even with CLOEXEC, dropping our copy then leaves a live endpoint
//! until the child execs, and the lifetime owner must refuse takeover.

mod fixture;

use fixture::{Stub, fixture, soon};
use squeal_daemon::{VERSION, socket::*};
use std::fs::{self, File};
use std::io::ErrorKind;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::Arc;

#[test]
fn only_the_owner_replaces_stale_sockets_and_cleans_up_its_own() {
    let (_tmp, scratch, lock) = fixture();
    let path = scratch.socket().unwrap();
    let stale = UnixListener::bind(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let serve = |file| Server::bind(&scratch, file, Arc::new(Stub));
    assert_eq!(serve(&lock).err().unwrap().kind(), ErrorKind::AddrInUse);
    assert!(UnixStream::connect(scratch.socket().unwrap()).is_ok());
    drop(stale);
    let other = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(scratch.lifetime_lock().unwrap())
        .unwrap();
    assert_eq!(serve(&other).err().unwrap().kind(), ErrorKind::WouldBlock);
    assert!(path.exists());
    let server = serve(&lock).unwrap();
    let first = ping(&scratch, soon()).unwrap();
    assert_eq!(first.lifecycle, Lifecycle::Starting);
    assert_eq!(first.clone_id, scratch.clone_id());
    assert_eq!(first.version, VERSION);
    server.ready();
    assert_eq!(ping(&scratch, soon()).unwrap().lifecycle, Lifecycle::Ready);
    let launch = squeal_daemon::launch::Launch::new(std::path::Path::new("/must-not-start"));
    let joined = squeal_daemon::launch::ensure(&scratch, &launch, soon(), ping).unwrap();
    assert_eq!(joined.incarnation, first.incarnation);
    assert_eq!(joined.launched, None);
    server.stopping();
    assert_eq!(
        ping(&scratch, soon()).unwrap().lifecycle,
        Lifecycle::Stopping
    );
    server.close().unwrap();
    assert!(!path.exists());
    assert!(other.try_lock().is_err());
    let next = serve(&lock).unwrap();
    assert_ne!(
        ping(&scratch, soon()).unwrap().incarnation,
        first.incarnation
    );
    fs::remove_file(&path).unwrap();
    let _replacement = UnixListener::bind(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(next.close().is_err());
    assert!(UnixStream::connect(scratch.socket().unwrap()).is_ok());
    fs::remove_file(path).unwrap();
}
