//! The user config's bytes through one descriptor (row 032-403, decision 25924).
//!
//! Opened nonblocking with symlinks followed, as `readFileSync` follows them, and checked on the
//! same descriptor, so a FIFO with no writer never blocks. Stable's own handling stays for a
//! missing file (`ENOENT`, `ENOTDIR`, `EISDIR`, a directory) and for every other open or read
//! error, a socket's `ENXIO` included: a note and the defaults. Two cases are refusals, never a
//! silently different pool: a FIFO or a device, which stable blocks on or parses, and a file past
//! [`MAX_BYTES`], which stable cannot read as text and which Rust does not read past either.

use std::fs::File;
use std::io::{self, Read as _};
use std::path::Path;

use crate::file::node_error;

/// The most bytes `readFileSync(path, "utf8")` turns into text on Node 22.19 and 26.13: 536,870,887
/// read, 536,870,888 refused (`ERR_STRING_TOO_LONG`, V8's string limit), multibyte text
/// included (measured by row 032-402). A larger file is refused unread.
pub const MAX_BYTES: u64 = 536_870_887;

/// What the descriptor gave.
#[derive(Debug)]
pub(crate) enum Read {
    /// `isMissing`: the defaults, with no problem.
    Missing,
    /// `String(error)` of the error Node would throw: one problem and the defaults.
    Unreadable(String),
    /// The whole file, at most the limit.
    Bytes(Vec<u8>),
}

/// The file at `path`, at most `limit` bytes; a refusal is the error.
pub(crate) fn read(path: &Path, limit: u64) -> io::Result<Read> {
    use rustix::fs::{Mode, OFlags, open};
    use rustix::io::Errno;
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let file = match open(path, flags, Mode::empty()) {
        Err(Errno::NOENT | Errno::NOTDIR | Errno::ISDIR) => return Ok(Read::Missing),
        Err(e) => {
            let error = io::Error::from_raw_os_error(e.raw_os_error());
            return Ok(Read::Unreadable(node_error(&error, "open", path)));
        }
        Ok(fd) => File::from(fd),
    };
    let meta = match file.metadata() {
        Ok(meta) => meta,
        Err(e) => return Ok(Read::Unreadable(node_error(&e, "fstat", path))),
    };
    let kind = meta.file_type();
    if kind.is_dir() {
        // `readFileSync` of a directory throws `EISDIR`, which `isMissing` counts as missing.
        return Ok(Read::Missing);
    }
    if !kind.is_file() {
        return Err(special(path, &kind));
    }
    if meta.len() > limit {
        return Err(too_large(path, &format!("is {} bytes", meta.len()), limit));
    }
    let mut bytes = Vec::new();
    if bytes.try_reserve_exact(meta.len() as usize).is_err() {
        return Err(no_memory(path, meta.len()));
    }
    // The file may grow on this descriptor after `fstat`: one byte past the limit is enough.
    let mut rest = file.take(limit + 1);
    let mut chunk = [0u8; 64 * 1024];
    loop {
        let n = match rest.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Ok(Read::Unreadable(node_error(&e, "read", path))),
        };
        if bytes.try_reserve(n).is_err() {
            return Err(no_memory(path, (bytes.len() + n) as u64));
        }
        bytes.extend_from_slice(&chunk[..n]);
    }
    if bytes.len() as u64 > limit {
        return Err(too_large(path, "grew while it was read", limit));
    }
    Ok(Read::Bytes(bytes))
}

/// A refusal: self-contained, with the path, the reason and a remedy, never the file's text.
fn refusal(kind: io::ErrorKind, path: &Path, reason: &str, remedy: &str) -> io::Error {
    io::Error::new(
        kind,
        format!(
            "personal settings file {} {reason}; Squeal will not guess host limits without it, \
             so work that needs them is refused. {remedy}",
            path.display()
        ),
    )
}

fn special(path: &Path, kind: &std::fs::FileType) -> io::Error {
    use std::os::unix::fs::FileTypeExt;
    let what = if kind.is_fifo() {
        "a FIFO (named pipe)"
    } else if kind.is_char_device() {
        "a character device"
    } else if kind.is_block_device() {
        "a block device"
    } else if kind.is_socket() {
        "a socket"
    } else {
        "a special file"
    };
    refusal(
        io::ErrorKind::Unsupported,
        path,
        &format!("is {what}, not a regular file"),
        "Replace it with a regular JSON file, or remove it to use the defaults.",
    )
}

fn too_large(path: &Path, what: &str, limit: u64) -> io::Error {
    refusal(
        io::ErrorKind::FileTooLarge,
        path,
        &format!("{what}, more than the {limit} bytes Squeal reads"),
        "Make it smaller, or remove it to use the defaults.",
    )
}

/// The two JSON readers disagree on accepted text: a defect, so no limit is guessed from it.
pub(super) fn disagreement(path: &Path, at: usize) -> io::Error {
    refusal(
        io::ErrorKind::InvalidData,
        path,
        &format!("could not be read consistently (byte {at})"),
        "Report it as a Squeal defect, or remove the file to use the defaults.",
    )
}

pub(super) fn no_memory(path: &Path, bytes: u64) -> io::Error {
    refusal(
        io::ErrorKind::OutOfMemory,
        path,
        &format!("could not be held in memory ({bytes} bytes)"),
        "Free memory or make the file smaller, or remove it to use the defaults.",
    )
}
