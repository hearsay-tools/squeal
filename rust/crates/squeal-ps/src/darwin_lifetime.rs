//! Darwin has no /proc/locks. Correlate one PID's lsof descriptors with
//! the clone's published socket and a nonblocking check of its lifetime lock.
use std::fs::{self, File, TryLockError};
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};

/// `lsof -Fftn`: each f starts a file; keep its type with its own name.
fn names<'a>(files: &'a str, kind: &'a str) -> impl Iterator<Item = &'a Path> {
    let mut matched = false;
    files.lines().filter_map(move |line| {
        if line.starts_with('f') || line.starts_with('p') {
            matched = false;
        } else if let Some(ty) = line.strip_prefix('t') {
            matched = ty == kind;
        } else if matched {
            return line
                .strip_prefix('n')
                .map(Path::new)
                .filter(|p| p.is_absolute());
        }
        None
    })
}

pub(super) fn paths(files: &str) -> Vec<String> {
    names(files, "REG")
        .filter_map(|p| p.to_str().map(str::to_owned))
        .collect()
}

pub(super) fn lock_path(files: &str) -> Option<PathBuf> {
    let path = names(files, "REG").find(|p| p.ends_with(".git/squeal/daemon-lifetime.lock"))?;
    Some(fs::canonicalize(path).unwrap_or_else(|_| path.to_owned()))
}

fn bound(path: &Path, socket: &str) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if name == socket {
        return true;
    }
    // bind(2) keeps the 24-hex staging address after Owner::bind publishes
    // it by rename. Only the matching socket in that same directory counts.
    name.len() == 24
        && name.bytes().all(|b| b.is_ascii_hexdigit())
        && fs::symlink_metadata(path.with_file_name(socket))
            .is_ok_and(|s| s.file_type().is_socket())
}

pub(super) fn held(files: &str, path: &Path) -> Option<bool> {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let common = canonical.parent()?.parent()?.to_str()?;
    let socket = format!("squeal-{}.sock", squeal_store::layout::clone_id_of(common));
    if !names(files, "REG").any(|p| {
        p == canonical
            || (p.ends_with("daemon-lifetime.lock")
                && fs::canonicalize(p).is_ok_and(|real| real == canonical))
    }) || !names(files, "unix").any(|p| bound(p, &socket))
    {
        return None;
    }
    // An open descriptor alone is not a flock. Never create a lock, wait
    // for it or probe an unrelated file. A successful probe releases on drop.
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut options = File::options();
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.read(true).open(path).ok()?;
    match file.try_lock() {
        Err(TryLockError::WouldBlock) => Some(true),
        Ok(()) => Some(false),
        Err(TryLockError::Error(_)) => None,
    }
}
