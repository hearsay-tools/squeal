//! Node's compile cache for the test hosts of this machine (032-1311), as the
//! launcher of 0.1.812 gives it to its daemon and so to every host.
//!
//! It is added to a copy of the environment, at the start of a host. Neither a
//! key nor the look at the daemon's settings can see it. The hosts of Vitest and
//! node:test keep it from their tests (`src/core/env/compile-cache.ts`). That of
//! Jest does not, so it gets none.
use rustix::{
    fs::{AtFlags, CWD, Dir, FileType, Mode, OFlags, fstat, openat, statat, unlinkat},
    io::Errno,
    process::geteuid,
};
use squeal_wire::HostRunner;
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::{CStr, OsStr, OsString},
    fs, io,
    os::{fd::OwnedFd, unix::fs::DirBuilderExt},
    path::{Path, PathBuf},
    sync::Mutex,
};

type Vars = BTreeMap<OsString, OsString>;

const CACHE: &str = "NODE_COMPILE_CACHE";
const OWN: &str = "SQUEAL_OWN_COMPILE_CACHE";
/// On the disk. A worktree takes about 2 MB with its own Vitest packages.
pub const MOST: u64 = 256 << 20;

/// The folders that hosts of this process got since `given` was asked. Each
/// comes from the environment of a worktree's session: the daemon has none. So
/// there are no more than worktrees.
static GIVEN: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// Without a new host a folder is as it was. A daemon at rest reads nothing.
pub fn given() -> BTreeSet<PathBuf> {
    std::mem::take(&mut *GIVEN.lock().unwrap())
}

/// Not the folder of 0.1.812, which nothing ever empties. Node makes one below
/// it for each of its versions and each user.
fn folder(vars: &Vars) -> Option<PathBuf> {
    let given = |name| vars.get(OsStr::new(name)).filter(|v| !v.is_empty());
    let base = match given("XDG_CACHE_HOME") {
        Some(dir) => PathBuf::from(dir),
        None => Path::new(given("HOME")?).join(".cache"),
    };
    base.is_absolute().then(|| base.join("squeal/host-cache"))
}

const HERE: OFlags = OFlags::DIRECTORY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

/// Itself no link: what is behind one is not Squeal's. One further up may be,
/// such as a `~/.cache` on another disk. What Node finds in it, it runs, and
/// Node lets the user's group write below it. So nobody else may get in.
fn open(dir: &Path) -> io::Result<OwnedFd> {
    let fd = openat(CWD, dir, HERE, Mode::empty())?;
    let stat = fstat(&fd)?;
    if stat.st_uid != geteuid().as_raw() || stat.st_mode & 0o777 != 0o700 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(fd)
}

/// Its real path, made if it is missing.
fn ready(dir: &Path) -> io::Result<PathBuf> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    open(dir)?;
    dir.canonicalize()
}

/// The user's own code that Node runs before Squeal hides the cache from tests:
/// it could hand the folder on to them. Node reads a name with `_` for `-` too,
/// and takes quotes and backslashes out first. A word of a path that looks like
/// such an option costs the cache and nothing else.
fn preloads(vars: &Vars) -> bool {
    let Some(options) = vars.get(OsStr::new("NODE_OPTIONS")) else {
        return false;
    };
    let options = options.to_string_lossy().replace(['"', '\\'], "");
    options.split_whitespace().any(|word| {
        let name = word.split('=').next().unwrap().replace('_', "-");
        matches!(
            name.as_str(),
            "-r" | "--require" | "--import" | "--loader" | "--experimental-loader"
        )
    })
}

/// Only where the user named none. Without a usable folder a host starts as
/// without a cache.
pub(in crate::assembly) fn give(mut vars: Vars, runner: HostRunner, root: &Path) -> Vars {
    let kept_from_tests = matches!(runner, HostRunner::Vitest | HostRunner::NodeTest);
    if kept_from_tests
        && !vars.contains_key(OsStr::new(CACHE))
        && !preloads(&vars)
        && let Some(dir) = folder(&vars).filter(|dir| !dir.starts_with(root))
        && let Ok(dir) = ready(&dir)
        && !dir.starts_with(root)
    {
        GIVEN.lock().unwrap().insert(dir.clone());
        vars.insert(CACHE.into(), dir.into());
        vars.insert(OWN.into(), "1".into());
    }
    vars
}

fn is_hex(name: &[u8]) -> bool {
    name.len() == 8 && name.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// `v26.13.0-x64-310b2ce3-1000`: its version, the processor, the tag of the
/// engine and the user.
fn of_version(name: &[u8]) -> bool {
    let mut parts = name.rsplitn(3, |b| *b == b'-');
    let uid = geteuid().as_raw().to_string();
    parts.next() == Some(uid.as_bytes())
        && parts.next().is_some_and(is_hex)
        && parts
            .next()
            .is_some_and(|rest| matches!(rest, [b'v', b'0'..=b'9', ..]) && rest.contains(&b'-'))
}

/// `9ac5647c`, or `9ac5647c.a1B2c3` while Node writes it.
fn of_entry(name: &[u8]) -> bool {
    let (entry, rest) = name.split_at(name.len().min(8));
    let writing = |rest: &[u8]| {
        rest.len() == 7 && rest[0] == b'.' && rest[1..].iter().all(u8::is_ascii_alphanumeric)
    };
    is_hex(entry) && (rest.is_empty() || writing(rest))
}

fn names(dir: &OwnedFd, of: fn(&[u8]) -> bool) -> io::Result<Vec<Box<CStr>>> {
    let mut names = vec![];
    for entry in Dir::read_from(dir)? {
        let entry = entry?;
        if of(entry.file_name().to_bytes()) {
            names.push(entry.file_name().into());
        }
    }
    Ok(names)
}

/// Node never removes anything there. Above `most` the oldest files go until
/// half is left. One that is still in use is written again at the next start.
///
/// Every step is from an opened folder and follows no link, and only what has a
/// name of Node's counts or goes. So whatever is put in the place of a folder
/// meanwhile, nothing outside of the cache is removed.
pub fn trim(dir: &Path, most: u64, stop: impl Fn() -> bool) -> io::Result<()> {
    let dir = match open(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        dir => dir?,
    };
    let (mut versions, mut files) = (vec![], vec![]);
    for name in names(&dir, of_version)? {
        // A link or a file of that name is not Node's.
        let Ok(version) = openat(&dir, &*name, HERE, Mode::empty()) else {
            continue;
        };
        for name in names(&version, of_entry)? {
            // A host may have replaced it meanwhile.
            if let Ok(stat) = statat(&version, &*name, AtFlags::SYMLINK_NOFOLLOW)
                && FileType::from_raw_mode(stat.st_mode) == FileType::RegularFile
            {
                let changed = (stat.st_mtime, stat.st_mtime_nsec);
                files.push((changed, stat.st_blocks as u64 * 512, versions.len(), name));
            }
        }
        versions.push(version);
        if stop() {
            return Ok(());
        }
    }
    let mut left: u64 = files.iter().map(|(_, size, ..)| size).sum();
    if left <= most {
        return Ok(());
    }
    files.sort_unstable();
    for (_, size, version, name) in files {
        if left <= most / 2 || stop() {
            break;
        }
        match unlinkat(&versions[version], &*name, AtFlags::empty()) {
            Err(e) if e != Errno::NOENT => return Err(e.into()),
            _ => left -= size,
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "compile_cache/tests.rs"]
mod tests;
