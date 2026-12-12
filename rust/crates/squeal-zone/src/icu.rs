//! The host zone as Node's `Date` finds it: V8 asks ICU's default zone, which ICU's
//! `TimeZone::detectHostTimeZone` (`i18n/timezone.cpp`) builds from `uprv_tzname` and
//! `uprv_timezone` (`common/putil.cpp`). ICU 78.1 and 77.1 (Node 26.13's 78.3, Node 22.19's
//! 77.1) hold the same code; `NOTES.md` quotes it.
//!
//! 1. `TZ` set and `isValidOlsonID` (non-digits without `,`, then at most two digits, then the
//!    end; or one of `PST8PDT`, `MST7MDT`, `CST6CDT`, `EST5EDT`): the ID is `TZ` without a
//!    leading `:` and a `posix/` or `right/` prefix. A POSIX rule such as
//!    `EST5EDT,M3.2.0,M11.1.0` is not valid, and reads as if `TZ` were unset.
//! 2. Else the system's: the name after `/zoneinfo/` in `realpath("/etc/localtime")` (or in its
//!    link, where the real path has none or ends in `posixrules`), without the prefixes, if
//!    valid. A copied `/etc/localtime` is matched by content (here: read as it is).
//! 3. An empty ID is ICU's unknown zone, UTC. A known ID is its zone, but one of 3 or 4
//!    characters whose raw offset differs from the C library's `timezone` is taken for an
//!    ambiguous abbreviation. That, and an ID ICU does not know, is a fixed zone at the C
//!    library's raw offset (`new SimpleTimeZone(rawOffset, id)`).
//!
//! ICU reads its own zone data; this reads the host's TZif files (`/usr/share/zoneinfo`), and
//! an ID is "known" when one of them holds it, or `tzdata.zi` links it to one. The C library's raw offset is glibc's reading of
//! the same `TZ` (`tzset`): the standard offset of the file it names, else of its POSIX text.

use std::path::{Path, PathBuf};

use crate::posix;
use crate::tzif::Tzif;

/// The host's zone: a fixed offset or a TZif zone, in seconds east of UTC.
#[derive(Debug, Clone, PartialEq)]
pub enum HostZone {
    Fixed(i64),
    File(Tzif),
}

impl HostZone {
    pub fn offset_at(&self, t: i64) -> i64 {
        match self {
            HostZone::Fixed(s) => *s,
            HostZone::File(z) => z.offset_at(t),
        }
    }
}

/// Where the host keeps its zone: `/etc/localtime` and `/usr/share/zoneinfo` in production.
#[derive(Debug, Clone)]
pub struct Files {
    pub localtime: PathBuf,
    pub zoneinfo: PathBuf,
}

impl Files {
    pub fn host() -> Files {
        Files {
            localtime: PathBuf::from("/etc/localtime"),
            zoneinfo: PathBuf::from("/usr/share/zoneinfo"),
        }
    }

    fn read(&self, path: &Path) -> Option<Tzif> {
        Tzif::parse(&std::fs::read(path).ok()?)
    }
}

/// ICU's `isValidOlsonID`.
pub fn valid_olson(id: &[u8]) -> bool {
    let mut i = 0;
    while i < id.len() && !id[i].is_ascii_digit() && id[i] != b',' {
        i += 1;
    }
    let max = i + 2;
    while i < id.len() && id[i].is_ascii_digit() && i < max {
        i += 1;
    }
    i == id.len() || [&b"PST8PDT"[..], b"MST7MDT", b"CST6CDT", b"EST5EDT"].contains(&id)
}

/// ICU's `skipZoneIDPrefix`: without `posix/` or `right/`.
fn skip_prefix(id: &[u8]) -> &[u8] {
    id.strip_prefix(b"posix/")
        .or_else(|| id.strip_prefix(b"right/"))
        .unwrap_or(id)
}

/// The name after `/zoneinfo/` in `path`.
fn zoneinfo_tail(path: &Path) -> Option<Vec<u8>> {
    let text = path.as_os_str().as_encoded_bytes();
    let at = text.windows(10).position(|w| w == b"/zoneinfo/")?;
    Some(text[at + 10..].to_vec())
}

/// How ICU names the host zone.
enum HostId {
    Named(Vec<u8>),
    /// `/etc/localtime` is no link to a zone name: its content, which ICU finds by search.
    Contents(Tzif),
    /// Nothing to read: ICU's last resort, the C library's abbreviation, is `UTC` here.
    Utc,
}

fn system_id(files: &Files) -> HostId {
    if let Ok(real) = std::fs::canonicalize(&files.localtime)
        && real != files.localtime
    {
        let mut tail = zoneinfo_tail(&real);
        if tail.as_deref().is_none_or(|t| t == b"posixrules") {
            tail = std::fs::read_link(&files.localtime)
                .ok()
                .and_then(|link| zoneinfo_tail(&link));
        }
        if let Some(tail) = tail {
            let id = skip_prefix(&tail);
            if valid_olson(id) {
                return HostId::Named(id.to_vec());
            }
        }
    }
    files
        .read(&files.localtime)
        .map_or(HostId::Utc, HostId::Contents)
}

fn host_id(tz: Option<&[u8]>, files: &Files) -> HostId {
    match tz {
        Some(tz) if valid_olson(tz) => {
            let id = tz.strip_prefix(b":").unwrap_or(tz);
            HostId::Named(skip_prefix(id).to_vec())
        }
        _ => system_id(files),
    }
}

/// The C library's raw offset for `tz` (glibc's `timezone`, negated), in seconds east of UTC.
fn raw_offset(tz: Option<&[u8]>, files: &Files) -> i64 {
    let Some(tz) = tz else {
        return files.read(&files.localtime).map_or(0, |z| z.std_offset());
    };
    // glibc: an empty `TZ` is `Universal`; a leading `:` is dropped; then a file, else rules.
    let name: &[u8] = if tz.is_empty() { b"Universal" } else { tz };
    let name = name.strip_prefix(b":").unwrap_or(name);
    if !name.is_empty() {
        let path = if name.starts_with(b"/") {
            PathBuf::from(String::from_utf8_lossy(name).into_owned())
        } else {
            files
                .zoneinfo
                .join(String::from_utf8_lossy(name).into_owned())
        };
        if let Some(zone) = files.read(&path) {
            return zone.std_offset();
        }
    }
    posix::std_offset(name).unwrap_or(0)
}

/// The zone ICU holds under `id`, as the host's file of that name.
fn known(id: &[u8], files: &Files) -> Option<Tzif> {
    let name = std::str::from_utf8(id).ok()?;
    // ICU IDs are names, never paths: no leading `/`, no `.`; and the two links glibc keeps.
    let path_like = name.starts_with('/') || name.contains('.') || name.contains("//");
    if path_like || name == "posixrules" || name == "localtime" {
        return None;
    }
    files
        .read(&files.zoneinfo.join(name))
        .or_else(|| files.read(&files.zoneinfo.join(link_target(name, files)?)))
}

/// The zone a backward link names (`L Asia/Kolkata Asia/Calcutta` in `tzdata.zi`), which ICU
/// knows while a host may ship no file for it (Ubuntu's `tzdata-legacy`).
fn link_target(name: &str, files: &Files) -> Option<String> {
    let text = std::fs::read_to_string(files.zoneinfo.join("tzdata.zi")).ok()?;
    text.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        let (kind, target, link) = (words.next()?, words.next()?, words.next()?);
        (kind == "L" && link == name).then(|| target.to_owned())
    })
}

/// The host zone for `TZ` (`None` when unset), as ICU resolves it.
pub fn resolve(tz: Option<&[u8]>, files: &Files) -> HostZone {
    let raw = raw_offset(tz, files);
    match host_id(tz, files) {
        HostId::Utc => HostZone::Fixed(0),
        HostId::Contents(zone) => HostZone::File(zone),
        HostId::Named(id) if id.is_empty() => HostZone::Fixed(0),
        HostId::Named(id) => match known(&id, files) {
            Some(zone) if (3..=4).contains(&id.len()) && zone.std_offset() != raw => {
                HostZone::Fixed(raw)
            }
            Some(zone) => HostZone::File(zone),
            None => HostZone::Fixed(raw),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn olson_ids_as_icu_reads_them() {
        for id in [
            "Europe/Warsaw",
            ":Europe/Warsaw",
            "Etc/GMT+12",
            "UTC0",
            "Foo5",
            "",
            "EST5EDT",
        ] {
            assert!(valid_olson(id.as_bytes()), "{id}");
        }
        for id in [
            "EST5EDT,M3.2.0,M11.1.0",
            "XXX-2YYY,M3.1.0,M10.1.0",
            "CET-1CEST",
            "A123",
        ] {
            assert!(!valid_olson(id.as_bytes()), "{id}");
        }
        assert_eq!(skip_prefix(b"right/UTC"), b"UTC");
        assert_eq!(skip_prefix(b"posix/Europe/Warsaw"), b"Europe/Warsaw");
    }

    /// A zoneinfo tree with Warsaw and UTC copied from the host, and `localtime` linked to one.
    fn tree(link_to: &str) -> Option<(PathBuf, Files)> {
        let warsaw = std::fs::read("/usr/share/zoneinfo/Europe/Warsaw").ok()?;
        let utc = std::fs::read("/usr/share/zoneinfo/UTC").ok()?;
        let dir = std::env::temp_dir().join(format!(
            "squeal-zone-{}-{}",
            std::process::id(),
            link_to.replace('/', "-")
        ));
        let zoneinfo = dir.join("zoneinfo");
        std::fs::create_dir_all(zoneinfo.join("Europe")).ok()?;
        std::fs::write(zoneinfo.join("Europe/Warsaw"), warsaw).ok()?;
        std::fs::write(zoneinfo.join("UTC"), utc).ok()?;
        let localtime = dir.join("localtime");
        let _ = std::fs::remove_file(&localtime);
        #[cfg(unix)]
        std::os::unix::fs::symlink(zoneinfo.join(link_to), &localtime).ok()?;
        Some((
            dir,
            Files {
                localtime,
                zoneinfo,
            },
        ))
    }

    #[test]
    fn an_invalid_tz_reads_the_system_zone_and_a_short_name_its_raw_offset() {
        let Some((dir, files)) = tree("Europe/Warsaw") else {
            return;
        };
        let summer = 1_782_907_200; // 2026-07-01T12:00Z
        let at = |tz: &str| resolve(Some(tz.as_bytes()), &files).offset_at(summer);
        assert_eq!(at("EST5EDT,M3.2.0,M11.1.0"), 7200);
        assert_eq!(resolve(None, &files).offset_at(summer), 7200);
        assert_eq!(at(":Europe/Warsaw"), 7200);
        assert_eq!(at("right/Europe/Warsaw"), 7200);
        assert_eq!(at(""), 0);
        assert_eq!(at("Foo5"), -18_000);
        assert_eq!(at("Squeal/No_Such_Zone"), 0);
        std::fs::remove_dir_all(dir).unwrap();
        // The system zone `UTC` is 3 long: against a rule's raw offset, ICU takes that offset.
        let Some((dir, files)) = tree("UTC") else {
            return;
        };
        assert_eq!(at_with(&files, "EST5EDT,M3.2.0,M11.1.0", summer), -18_000);
        assert_eq!(at_with(&files, "CET-1CEST", summer), 3600);
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn at_with(files: &Files, tz: &str, t: i64) -> i64 {
        resolve(Some(tz.as_bytes()), files).offset_at(t)
    }
}
