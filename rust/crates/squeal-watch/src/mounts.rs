//! 032-1220. What is mounted over a folder hides it, and no event says so: the
//! watches stay on what nobody sees any more.
use std::collections::HashSet;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

/// The mounts that this process sees. None: they cannot be read.
pub(super) struct Mounts(Option<Vec<u8>>);

impl Mounts {
    pub fn now() -> Self {
        Self(std::fs::read("/proc/self/mountinfo").ok())
    }

    /// Is there no such mount? False also if nobody can say.
    pub fn none(&self, counts: impl Fn(&Path) -> bool) -> bool {
        let places = self.0.as_deref().map(places);
        places.is_some_and(|all| !all.iter().any(|mount| counts(&point(mount))))
    }

    /// Did a mount come or go until `now` that counts? Most of them are of
    /// containers and services, and say nothing about the files here.
    pub fn moved(&self, now: &Self, counts: impl Fn(&Path) -> bool) -> bool {
        match (&self.0, &now.0) {
            (Some(before), Some(now)) if before != now => {
                let (before, now) = (places(before), places(now));
                (before.symmetric_difference(&now)).any(|mount| counts(&point(mount)))
            }
            (before, now) => before.is_some() != now.is_some(),
        }
    }
}

/// Of each mount its number, that of its parent, the device, the folder of it
/// that is mounted, and where. The rest is about how it may be used.
fn places(info: &[u8]) -> HashSet<Vec<&[u8]>> {
    let lines = info.split(|b| *b == b'\n').filter(|line| !line.is_empty());
    lines
        .map(|line| line.split(|b| *b == b' ').take(5).collect())
        .collect()
}

/// The kernel writes a space, a tab, a line end and a backslash as `\ooo`.
fn point(mount: &[&[u8]]) -> PathBuf {
    let text = mount.get(4).copied().unwrap_or_default();
    let (mut path, mut at) = (Vec::with_capacity(text.len()), 0);
    while at < text.len() {
        let octal = text.get(at..at + 4).filter(|code| code[0] == b'\\');
        let octal = octal.and_then(|code| std::str::from_utf8(&code[1..]).ok());
        let byte = octal.and_then(|code| u8::from_str_radix(code, 8).ok());
        path.push(byte.unwrap_or(text[at]));
        at += if byte.is_some() { 4 } else { 1 };
    }
    OsString::from_vec(path).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: &str = "22 1 8:1 / / rw,relatime shared:1 - ext4 /dev/sda1 rw\n";

    fn moved(before: Option<&str>, now: Option<&str>) -> bool {
        let of = |text: Option<&str>| Mounts(text.map(|t| [HERE, t].concat().into()));
        let mounts = of(now);
        assert_eq!(mounts.none(|_| false), now.is_some());
        assert!(!mounts.none(|at| at == Path::new("/")));
        assert!(!mounts.moved(&of(now), |_| true));
        of(before).moved(&mounts, |at| at.starts_with("/my repo"))
    }

    #[test]
    fn only_a_mount_that_counts_is_news() {
        let src = "90 22 8:1 /other /my\\040repo/src rw - ext4 /dev/sda1 rw\n";
        let again = "91 22 8:1 /other /my\\040repo/src rw - ext4 /dev/sda1 rw\n";
        let used = "90 22 8:1 /other /my\\040repo/src ro shared:7 - ext4 /dev/sda1 rw\n";
        let away = "92 22 0:50 / /var/lib/box/merged rw - overlay overlay rw\n";
        let like = "93 22 0:50 / /my\\040repository rw - tmpfs tmpfs rw\n";
        assert!(moved(Some(""), Some(src)) && moved(Some(src), Some("")));
        assert!(
            moved(Some(src), Some(again)),
            "another one at the same place"
        );
        assert!(!moved(Some(src), Some(used)));
        assert!(!moved(Some(""), Some(away)) && !moved(Some(away), Some("")));
        assert!(!moved(Some(""), Some(like)));
        assert!(moved(Some(""), None) && moved(None, Some("")));
        assert!(!moved(None, None));
    }

    #[test]
    fn a_path_is_as_the_kernel_escapes_it() {
        let mount = |at| point(&[b"1", b"2", b"8:1", b"/", at]);
        assert_eq!(mount(b"/a\\040b\\134040"), Path::new("/a b\\040"));
        assert_eq!(mount(b"/a\\9\\04"), Path::new("/a\\9\\04"));
        assert_eq!(point(&[b"1"]), Path::new(""));
    }
}
