//! 005 D4: the root instruction files, even ignored ones, then the nested
//! destinations `init --block` accepts. Edit each real target just once.
use super::{Repo, git};
use crate::setup::block::{NAMES, ROOT_FILES, without_block};
use rustix::fs::{
    AtFlags, FileType, Mode, OFlags, open, openat, readlinkat, renameat, statat, unlinkat,
};
use std::{
    collections::HashSet,
    ffi::OsStr,
    fs::File,
    io::{self, Read, Write},
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
};

fn nested(repo: &Repo) -> io::Result<Vec<PathBuf>> {
    let listed = git(repo)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
        ])
        .args(NAMES.map(|name| format!(":(glob)**/{name}")))
        .output()?;
    if !listed.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&listed.stderr).trim().to_owned(),
        ));
    }
    let mut files: Vec<_> = listed
        .stdout
        .split(|b| *b == 0)
        .filter(|s| !s.is_empty())
        .map(|s| PathBuf::from(OsStr::from_bytes(s)))
        .filter(|p| !ROOT_FILES.iter().any(|name| p == Path::new(name)))
        .collect();
    files.sort();
    files.dedup();
    Ok(files)
}

/// As in stable, a refused write is an error (exit 1), not just an
/// unterminated block (exit 3). Still finish the other files.
pub(super) fn remove(repo: &Repo, removed: &mut Vec<String>, failures: &mut Vec<String>) -> bool {
    let mut write_denied = false;
    let root = &repo.root;
    let files = nested(repo).unwrap_or_else(|e| {
        failures.push(format!(
            "{}: could not list nested instruction files ({e})",
            root.display()
        ));
        vec![]
    });
    let mut seen = HashSet::new();
    for path in ROOT_FILES.map(PathBuf::from).into_iter().chain(files) {
        let (parent, target) = match resolve(root, path.clone()) {
            Ok(pair) => pair,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => {
                failures.push(format!(
                    "{}: {e}; check its Squeal block by hand",
                    root.join(path).display()
                ));
                continue;
            }
        };
        let name = target.file_name().unwrap();
        let full = root.join(&target);
        if !seen.insert(full.clone()) {
            continue;
        }
        match edit(&parent, name, &mut write_denied) {
            Ok(Some(message)) => removed.push(format!("{}{message}", full.display())),
            Ok(None) => (),
            Err(e) => failures.push(format!("{}: {e}", full.display())),
        }
    }
    write_denied
}

const PIN: OFlags = OFlags::CLOEXEC
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK);
const READ: OFlags = PIN.union(OFlags::RDONLY);

/// Expand each link ourselves, never letting the kernel follow one. Restart
/// inside the root for each expansion. Keep the final directory open through
/// the replacement so even a parent swapped for a link cannot redirect it.
fn resolve(root: &Path, mut path: PathBuf) -> io::Result<(File, PathBuf)> {
    let outside = || io::Error::other("refusing a path outside the worktree");
    'links: for _ in 0..=40 {
        let mut dir = File::from(open(root, READ | OFlags::DIRECTORY, Mode::empty())?);
        let mut resolved = PathBuf::new();
        let mut parts = path.iter();
        while let Some(part) = parts.next() {
            if part == "." {
                continue;
            }
            if part == ".." {
                if !resolved.pop() {
                    return Err(outside());
                }
                path = resolved.join(parts.as_path());
                continue 'links;
            }
            if part == "/" || part.as_bytes().eq_ignore_ascii_case(b".git") {
                return Err(outside());
            }
            let info = statat(&dir, part, AtFlags::SYMLINK_NOFOLLOW)?;
            if FileType::from_raw_mode(info.st_mode) == FileType::Symlink {
                let link = readlinkat(&dir, part, Vec::new())?;
                let to = Path::new(OsStr::from_bytes(link.as_bytes()));
                let next = if to.is_absolute() {
                    to.strip_prefix(root).map_err(|_| outside())?.to_owned()
                } else {
                    resolved.join(to)
                };
                path = next.join(parts.as_path());
                continue 'links;
            }
            resolved.push(part);
            if parts.as_path().as_os_str().is_empty() {
                if FileType::from_raw_mode(info.st_mode) != FileType::RegularFile {
                    return Err(io::Error::other("not a regular instruction file"));
                }
                return Ok((dir, resolved));
            }
            dir = File::from(openat(&dir, part, READ | OFlags::DIRECTORY, Mode::empty())?);
        }
        return Err(io::Error::other("not an instruction file"));
    }
    Err(io::Error::other("too many links in instruction path"))
}

fn edit(parent: &File, name: &OsStr, write_denied: &mut bool) -> io::Result<Option<&'static str>> {
    let mut file = File::from(openat(parent, name, READ, Mode::empty())?);
    let meta = file.metadata()?;
    if !meta.is_file() || meta.nlink() != 1 {
        return Err(io::Error::other("unsafe instruction file"));
    }
    let mut text = String::new();
    file.read_to_string(&mut text)?;
    let Some(rest) = without_block(&text).map_err(|line| {
        io::Error::other(format!(
            "its Squeal block begins at line {line} with no end marker; delete it by hand"
        ))
    })?
    else {
        return Ok(None);
    };
    let mut unchanged = |access| -> io::Result<()> {
        // Rename only needs directory access. Require the same write access
        // as editing this file in place, without truncating it. Unlink does not.
        let fd = openat(parent, name, PIN | access, Mode::empty())
            .map_err(io::Error::from)
            .inspect_err(|e| {
                *write_denied |=
                    access == OFlags::WRONLY && e.kind() == io::ErrorKind::PermissionDenied;
            })?;
        let current = File::from(fd).metadata()?;
        let identity =
            |m: &std::fs::Metadata| (m.dev(), m.ino(), m.len(), m.ctime(), m.ctime_nsec());
        if identity(&current) != identity(&meta) {
            return Err(io::Error::other("instruction file changed during remove"));
        }
        Ok(())
    };
    if rest.is_empty() {
        unchanged(OFlags::RDONLY)?;
        unlinkat(parent, name, AtFlags::empty())?;
        return Ok(Some(
            " (it held only the Squeal block: the deletion is a change to commit)",
        ));
    }
    let tmp = format!(".squeal-{}.tmp", std::process::id());
    let mut out = File::from(openat(
        parent,
        &tmp,
        OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY | OFlags::CLOEXEC,
        Mode::RUSR | Mode::WUSR,
    )?);
    let mut replace = || -> io::Result<()> {
        out.write_all(rest.as_bytes())?;
        out.set_permissions(meta.permissions())?;
        unchanged(OFlags::WRONLY)?;
        Ok(renameat(parent, &tmp, parent, name)?)
    };
    replace().inspect_err(|_| {
        let _ = unlinkat(parent, &tmp, AtFlags::empty());
    })?;
    Ok(Some(": the Squeal block (a change to commit)"))
}
