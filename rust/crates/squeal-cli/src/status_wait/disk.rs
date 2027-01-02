//! 032-1207: the named paths as the disk had them when a look began. An answer
//! that rests on an older look compares them again. What cannot be compared
//! is never taken for unchanged.
use super::*;
use std::{io::ErrorKind, os::unix::fs::MetadataExt};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Stamp {
    /// Size, inode, and the times of the content and of the inode.
    File([i64; 6]),
    Gone,
    /// What is in it can change unseen.
    Folder,
    /// A link or a pattern: so can what it stands for.
    Unknown,
}

impl Stamp {
    pub fn of(root: &Path, path: &str, dir: bool) -> Self {
        if dir {
            return Self::Folder;
        }
        match std::fs::symlink_metadata(root.join(path)) {
            Ok(m) if m.is_file() => Self::File([
                m.size().cast_signed(),
                m.ino().cast_signed(),
                m.mtime(),
                m.mtime_nsec(),
                m.ctime(),
                m.ctime_nsec(),
            ]),
            Err(e)
                if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
                    && !path.contains(['*', '?', '[', '{']) =>
            {
                Self::Gone
            }
            _ => Self::Unknown,
        }
    }
}

/// Whether one of the paths changed. `None`: the disk cannot tell.
pub(super) fn moved(then: &[Stamp], now: &[Stamp]) -> Option<bool> {
    if then != now {
        return Some(true);
    }
    let told = |s: &Stamp| !matches!(s, Stamp::Folder | Stamp::Unknown);
    now.iter().all(told).then_some(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_file_or_a_gone_one_can_be_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let at = |path: &str| dir.path().join(path);
        std::fs::write(at("a.mjs"), "one").unwrap();
        std::fs::write(at("[id].mjs"), "one").unwrap();
        std::fs::create_dir(at("sub")).unwrap();
        std::os::unix::fs::symlink(at("a.mjs"), at("link.mjs")).unwrap();
        let stamp = |path: &str| [Stamp::of(dir.path(), path, path == "sub")];
        for path in ["a.mjs", "[id].mjs", "gone.mjs", "a.mjs/below"] {
            assert_eq!(moved(&stamp(path), &stamp(path)), Some(false), "{path}");
        }
        for path in ["sub", "link.mjs", "*.mjs", "{a,b}.mjs"] {
            assert_eq!(moved(&stamp(path), &stamp(path)), None, "{path}");
        }
        let (file, gone) = (stamp("a.mjs"), stamp("gone.mjs"));
        std::fs::write(at("a.mjs"), "other bytes").unwrap();
        std::fs::write(at("gone.mjs"), "").unwrap();
        assert_eq!(moved(&file, &stamp("a.mjs")), Some(true));
        assert_eq!(moved(&gone, &stamp("gone.mjs")), Some(true));
        let file = stamp("a.mjs");
        std::fs::remove_file(at("a.mjs")).unwrap();
        assert_eq!(moved(&file, &stamp("a.mjs")), Some(true));
        // One that cannot be compared does not hide another that changed.
        let then = [Stamp::Unknown, Stamp::Gone];
        assert_eq!(
            moved(&then, &[Stamp::Unknown, Stamp::File([0; 6])]),
            Some(true)
        );
    }
}
