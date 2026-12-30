//! Source names come from the ledger and provider, not trusted absolute paths.
//! Pin each directory while opening its child. Check the descriptor we read,
//! not a preceding stat of a name the editor may already have replaced.
use rustix::fs::{Mode, OFlags, open, openat, readlinkat};
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

pub(crate) const UNAVAILABLE: &str =
    "lint source unavailable: expected a readable regular file inside the worktree";

const READ: OFlags = OFlags::RDONLY
    .union(OFlags::CLOEXEC)
    .union(OFlags::NONBLOCK)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NOCTTY);
const DIR: OFlags = READ.union(OFlags::DIRECTORY);

fn parent<'a>(root: &Path, path: &'a str) -> io::Result<(File, &'a str)> {
    let mut at = open(root, DIR, Mode::empty())?;
    let mut parts = path.split('/').peekable();
    while let Some(name) = parts.next() {
        if matches!(name, "" | "." | "..") {
            break;
        }
        if parts.peek().is_none() {
            return Ok((at.into(), name));
        }
        at = openat(at, name, DIR, Mode::empty())?;
    }
    Err(io::ErrorKind::InvalidInput.into())
}

pub(crate) fn lookup(root: &Path, path: &str) -> io::Result<File> {
    if matches!(path, "" | ".") {
        return Ok(open(root, DIR, Mode::empty())?.into());
    }
    let (at, name) = parent(root, path)?;
    Ok(openat(at, name, READ, Mode::empty())?.into())
}

pub(crate) fn regular(root: &Path, path: &str) -> io::Result<File> {
    let file = lookup(root, path)?;
    if !file.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(file)
}

/// Moves with each write, also one that puts the same bytes back. None: there
/// is no such file.
pub(crate) type Stamp = Option<(i64, i64, u64, u64, u64)>;
pub(crate) fn stamp(root: &Path, path: &str) -> Stamp {
    use std::os::unix::fs::MetadataExt;
    let m = regular(root, path).ok()?.metadata().ok()?;
    Some((m.ctime(), m.ctime_nsec(), m.dev(), m.ino(), m.size()))
}

pub(crate) fn read(root: &Path, path: &str) -> io::Result<Vec<u8>> {
    let mut bytes = vec![];
    regular(root, path)?.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// The ledger includes a link's literal spelling in whole-program segments.
/// Never treat that spelling as source text or follow the target.
pub(super) fn segment(root: &Path, path: &str) -> io::Result<Vec<u8>> {
    read(root, path).or_else(|_| {
        let (at, name) = parent(root, path)?;
        Ok(readlinkat(at, name, Vec::new())?.into_bytes())
    })
}

/// Absence is an input only when the name was optional. A failed read,
/// including a failed type check, is never evidence of absence.
pub(crate) fn optional(root: &Path, path: &str) -> Result<Option<Vec<u8>>, super::LintOff> {
    match regular(root, path) {
        Ok(mut file) => {
            let mut bytes = vec![];
            file.read_to_end(&mut bytes)
                .map_err(|_| unavailable(path))?;
            Ok(Some(bytes))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(unavailable(path)),
    }
}

// The provider boundary carries only a reason string (as for load timeouts).
// Unlike a provider strike, an input failure is retried on the next pass.
pub(crate) const INPUT_ERROR: &str = "lint input unavailable: ";
pub(crate) fn unavailable(path: &str) -> super::LintOff {
    super::LintOff {
        off: format!("{INPUT_ERROR}{path} (cannot prove its in-worktree bytes)"),
    }
}
/// Its bytes are as before, so no revision needs to follow: Git may ignore the file.
pub(crate) const WRITTEN: &str = " (written while the tool ran)";
pub(crate) fn written(path: &str) -> super::LintOff {
    super::LintOff {
        off: format!("{INPUT_ERROR}{path}{WRITTEN}"),
    }
}

/// The key can stop at the nearest config. The proof covers *every* ancestor,
/// including the root and folders shared by several paths in a part.
pub(crate) fn folders<'a>(
    paths: impl IntoIterator<Item = &'a str>,
) -> std::collections::BTreeSet<&'a Path> {
    let mut dirs = std::collections::BTreeSet::from([Path::new("")]);
    for path in paths {
        for dir in Path::new(path).ancestors().skip(1) {
            if !dirs.insert(dir) {
                break;
            }
        }
    }
    dirs
}
