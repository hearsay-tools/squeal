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

pub(super) fn lookup(root: &Path, path: &str) -> io::Result<File> {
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
