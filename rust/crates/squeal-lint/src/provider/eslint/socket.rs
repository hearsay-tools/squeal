//! One connection per bridge. Remove the rendezvous as soon as both ends exist.
use super::EslintOptions;
use squeal_hosts::process::group::GroupProcess;
use std::{
    ffi::OsStr,
    fs::{self, DirBuilder},
    hash::{BuildHasher, RandomState},
    io,
    os::unix::{
        fs::DirBuilderExt,
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

struct Rendezvous(PathBuf);
impl Drop for Rendezvous {
    fn drop(&mut self) {
        // Best effort, including bind/spawn failures where no socket may exist.
        let _ = fs::remove_file(self.0.join("bridge"));
        let _ = fs::remove_dir(&self.0);
    }
}

pub(super) fn connect(
    options: &EslintOptions,
    since: Instant,
    spawn: impl FnOnce(&Path) -> io::Result<GroupProcess>,
) -> io::Result<(GroupProcess, UnixStream)> {
    // Leave room for /sq-<16 hex>/bridge within macOS's 104-byte sun_path.
    let tmp = options
        .env
        .get(OsStr::new("TMPDIR"))
        .map(Path::new)
        .filter(|p| p.is_absolute() && p.to_str().is_some_and(|s| s.len() <= 70))
        .unwrap_or(Path::new("/tmp"));
    let dir = tmp.join(format!("sq-{:016x}", RandomState::new().hash_one(())));
    DirBuilder::new().mode(0o700).create(&dir)?;
    let private = Rendezvous(dir);
    let path = private.0.join("bridge");
    let listener = UnixListener::bind(&path)?;
    listener.set_nonblocking(true)?;
    let mut group = spawn(&path)?;
    let budget = Duration::from_millis(options.start_ms);
    loop {
        match listener.accept() {
            Ok((socket, _)) => {
                // BSD may inherit the listener's nonblocking flag. The I/O threads block.
                socket.set_nonblocking(false)?;
                return Ok((group, socket));
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => (),
            Err(e) => return Err(e),
        }
        if let Some(exit) = group.try_wait() {
            return Err(io::Error::other(format!(
                "bridge exited before connecting: {exit:?}"
            )));
        }
        let left = budget.saturating_sub(since.elapsed());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        thread::sleep(left.min(Duration::from_millis(2)));
    }
}
