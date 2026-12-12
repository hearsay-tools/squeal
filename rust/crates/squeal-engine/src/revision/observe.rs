//! Settled git blob reads and the in-memory racy bit (001 D2/D3, 011-204).

use std::{io, sync::Arc};

/// The four `file_hashes` fields. Negative ctime is the TS unsettled sentinel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FileStat {
    pub mtime_ms: f64,
    pub ctime_ms: f64,
    pub size: u64,
    pub inode: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub stat: FileStat,
    pub hash: Arc<str>,
}

/// `None` means no file or symlink, never a failed observation. Times in epoch ms.
pub trait Source {
    fn stat(&mut self, path: &[u8]) -> io::Result<Option<FileStat>>;
    fn hash(&mut self, path: &[u8]) -> io::Result<Option<String>>;
    fn now(&mut self) -> i64;
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Observation {
    Reused,
    Absent,
    Set(Record, bool),
}

/// The stat after a moving read becomes the next before. An exhausted read
/// cannot prove a key. Fail the batch for retry rather than publish its bytes.
pub(super) fn observe(
    source: &mut impl Source,
    path: &[u8],
    trusted: Option<&Record>,
) -> io::Result<Observation> {
    let Some(mut before) = source.stat(path)? else {
        return Ok(Observation::Absent);
    };
    if before.ctime_ms >= 0.0 && trusted.is_some_and(|record| record.stat == before) {
        return Ok(Observation::Reused);
    }
    for _ in 0..3 {
        let hashed_at = source.now();
        let Some(hash) = source.hash(path)? else {
            return Ok(Observation::Absent);
        };
        let Some(after) = source.stat(path)? else {
            return Ok(Observation::Absent);
        };
        if before == after {
            let racy = hashed_at as f64 - after.mtime_ms < 2000.0;
            return Ok(Observation::Set(
                Record {
                    stat: after,
                    hash: hash.into(),
                },
                racy,
            ));
        }
        before = after;
    }
    Err(io::Error::new(
        io::ErrorKind::WouldBlock,
        "stat changed across three reads",
    ))
}
