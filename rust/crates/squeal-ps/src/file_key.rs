//! `fileKey` (`src/core/ps/proc.ts`): the key `/proc/locks` names a file by.

use std::path::Path;

/// `fileKey(path)`: `statSync(path)`'s device as glibc's `major` and `minor` split it, in hex,
/// and its inode: the key `/proc/locks` names the file by.
#[cfg(unix)]
pub fn file_key(path: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(path).ok()?;
    Some(device_key(meta.dev(), meta.ino()))
}

#[cfg(not(unix))]
pub fn file_key(_path: &Path) -> Option<String> {
    None
}

/// glibc's `major` and `minor` (`sys/sysmacros.h`) of `dev`, as `fileKey` computes them.
pub fn device_key(dev: u64, ino: u64) -> String {
    let major = ((dev & 0xfff00) >> 8) | ((dev & 0xffff_f000_0000_0000) >> 32);
    let minor = (dev & 0xff) | ((dev & 0xfff_fff0_0000) >> 12);
    format!("{major:02x}:{minor:02x}:{ino}")
}

/// `key.slice(key.lastIndexOf(":") + 1)`.
pub fn inode_of(key: &str) -> &str {
    key.rfind(':').map_or(key, |at| &key[at + 1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_key_splits_as_glibc() {
        // makedev(0x103, 2) and makedev(0, 0x2c): `/proc/locks` prints the device in hex.
        assert_eq!(device_key(0x1_0302, 537_238_177), "103:02:537238177");
        assert_eq!(device_key(0x2c, 1234), "00:2c:1234");
        // glibc's `makedev`, majors and minors past 12 and 8 bits included.
        let makedev = |major: u64, minor: u64| {
            ((major & 0xfff) << 8)
                | ((major & 0xffff_f000) << 32)
                | (minor & 0xff)
                | ((minor & 0xffff_ff00) << 12)
        };
        for (major, minor) in [
            (0, 0),
            (8, 1),
            (0xabc, 0x45),
            (0x12_3abc, 0x678_9a45),
            (u32::MAX as u64, u32::MAX as u64),
        ] {
            let want = format!("{major:02x}:{minor:02x}:7");
            assert_eq!(device_key(makedev(major, minor), 7), want);
        }
    }
}
