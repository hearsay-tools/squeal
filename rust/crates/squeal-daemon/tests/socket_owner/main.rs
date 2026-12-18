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
    // Set the mask before the test process starts, never in a threaded owner.
    if std::env::var_os("SQUEAL_SOCKET_MASK_CHILD").is_none() {
        let status = std::process::Command::new("sh")
            .args(["-c", "umask 002; exec \"$0\""])
            .arg(std::env::current_exe().unwrap())
            .env("SQUEAL_SOCKET_MASK_CHILD", "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let (_tmp, scratch, lock) = fixture();
    let path = scratch.socket().unwrap();
    let stale = UnixListener::bind(&path).unwrap();
    let serve = |file| Server::bind(&scratch, file, Arc::new(Stub));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(scratch.socket().is_err());
    assert!(serve(&lock).is_err());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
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
    #[cfg(target_os = "linux")]
    let publication = watch(&path);
    let ready = std::sync::Barrier::new(2);
    let next = std::thread::scope(|scope| {
        let observer = scope.spawn(|| {
            ready.wait();
            let end = soon();
            loop {
                let socket = scratch.socket().unwrap();
                if let Ok(stat) = fs::symlink_metadata(&socket) {
                    assert_eq!(stat.permissions().mode() & 0o777, 0o600);
                    return UnixStream::connect(socket).unwrap();
                }
                assert!(std::time::Instant::now() < end, "socket not published");
                std::thread::yield_now();
            }
        });
        ready.wait();
        let next = serve(&lock).unwrap();
        observer.join().unwrap();
        next
    });
    #[cfg(target_os = "linux")]
    publication();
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

// Catch direct publication even if the observer missed the entire chmod window.
#[cfg(target_os = "linux")]
fn watch(path: &std::path::Path) -> impl FnOnce() + '_ {
    use rustix::fs::inotify::{self, CreateFlags, ReadFlags, WatchFlags};
    use std::os::unix::ffi::OsStrExt;
    let fd = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK).unwrap();
    inotify::add_watch(
        &fd,
        path.parent().unwrap(),
        WatchFlags::CREATE | WatchFlags::MOVED_TO,
    )
    .unwrap();
    move || {
        let mut buffer = [std::mem::MaybeUninit::uninit(); 512];
        let mut reader = inotify::Reader::new(&fd, &mut buffer);
        loop {
            let event = reader.next().unwrap();
            if event.file_name().unwrap().to_bytes() == path.file_name().unwrap().as_bytes() {
                assert!(event.events().contains(ReadFlags::MOVED_TO));
                break;
            }
        }
    }
}
