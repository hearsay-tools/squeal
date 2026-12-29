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

pub(super) fn reusable(trusted: Option<&Record>, before: FileStat) -> bool {
    before.ctime_ms >= 0.0 && trusted.is_some_and(|record| record.stat == before)
}

/// The stat after a moving read becomes the next before. An exhausted read
/// cannot prove a key. Fail the batch for retry rather than publish its bytes.
pub(super) fn observe(
    source: &mut impl Source,
    path: &[u8],
    trusted: Option<&Record>,
    inspected: Option<FileStat>,
) -> io::Result<Observation> {
    let mut before = match inspected {
        Some(stat) => stat,
        None => match source.stat(path)? {
            Some(stat) => stat,
            None => return Ok(Observation::Absent),
        },
    };
    if reusable(trusted, before) {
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

#[cfg(test)]
mod tests {
    use super::*;

    struct Moving(FileStat, usize);
    impl Source for Moving {
        fn stat(&mut self, _: &[u8]) -> io::Result<Option<FileStat>> {
            assert_ne!(self.1, 0, "repeated the initial stat");
            self.0.size += 1;
            Ok(Some(self.0))
        }
        fn hash(&mut self, _: &[u8]) -> io::Result<Option<String>> {
            self.1 += 1;
            Ok(Some(String::from("moving")))
        }
        fn now(&mut self) -> i64 {
            3000
        }
    }

    #[test]
    fn live_initial_stat_never_shortcuts_untrusted_or_unsettled_reads() {
        let mut stat = FileStat {
            inode: 1,
            size: 2,
            mtime_ms: 1001.,
            ctime_ms: 1001.,
        };
        let record = Record {
            stat,
            hash: "old".into(),
        };
        let mut source = Moving(stat, 0);
        assert_eq!(
            observe(&mut source, b"file", Some(&record), Some(stat)).unwrap(),
            Observation::Reused
        );
        let unsettled = Record {
            stat: FileStat {
                ctime_ms: -1.,
                ..stat
            },
            hash: "old".into(),
        };
        for (trusted, ctime) in [
            (None, 1001.),
            (Some(&record), 1002.),
            (Some(&unsettled), -1.),
        ] {
            stat.ctime_ms = ctime;
            let mut source = Moving(stat, 0);
            let error = observe(&mut source, b"file", trusted, Some(stat)).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
            assert_eq!(source.1, 3);
        }
    }
}
