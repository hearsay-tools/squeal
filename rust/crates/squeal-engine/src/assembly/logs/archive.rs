//! 032-1131. The files read by `why` outlive the runner's scratch. No
//! reporter, late child or remote machine gets a path into the store.
use super::*;
use crate::assembly::WorktreeEngine;
use rustix::fs::{RenameFlags, fchmod, mkdirat, renameat_with};
use std::os::unix::fs::MetadataExt;

fn private(dir: &OwnedFd, name: &str, new: bool) -> io::Result<OwnedFd> {
    if name.is_empty() || matches!(name, "." | "..") || name.contains('/') {
        return Err(io::Error::other("not a log component"));
    }
    if let Err(e) = mkdirat(dir, name, Mode::from_raw_mode(0o700))
        && (new || e != rustix::io::Errno::EXIST)
    {
        return Err(e.into());
    }
    Ok(openat(dir, name, DIR, Mode::empty())?)
}

fn output(dir: &OwnedFd, name: &str) -> io::Result<File> {
    Ok(openat(
        dir,
        name,
        OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
        Mode::from_raw_mode(0o600),
    )?
    .into())
}

// Pin a single regular file. Take it over without needing space for a
// second copy. Never publish a link if the source moved under us.
fn transfer(src: &OwnedFd, dst: &OwnedFd, name: &str) -> io::Result<()> {
    let st = statat(src, name, AtFlags::SYMLINK_NOFOLLOW)?;
    if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile || st.st_nlink != 1 {
        return Ok(());
    }
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let file = File::from(openat(src, name, flags, Mode::empty())?);
    let meta = file.metadata()?;
    if !meta.is_file()
        || meta.nlink() != 1
        || (meta.dev(), meta.ino()) != (st.st_dev as u64, st.st_ino as u64)
    {
        return Ok(());
    }
    const PART: &str = ".saving";
    match renameat_with(src, name, dst, PART, RenameFlags::NOREPLACE) {
        Ok(()) => {
            let moved = statat(dst, PART, AtFlags::SYMLINK_NOFOLLOW)?;
            if (moved.st_dev, moved.st_ino) != (st.st_dev, st.st_ino) || moved.st_nlink != 1 {
                return Err(io::Error::other("run output replaced"));
            }
            fchmod(&file, Mode::from_raw_mode(0o600))?;
            renameat_with(dst, PART, dst, name, RenameFlags::NOREPLACE)?;
        }
        Err(rustix::io::Errno::XDEV | rustix::io::Errno::NOTSUP | rustix::io::Errno::NOSYS) => {
            // Scratch and store on different mounts. Bound the fallback at
            // the observed length, even if a late child keeps writing.
            let mut out = output(dst, name)?;
            if let Err(e) = io::copy(&mut file.take(meta.len()), &mut out) {
                // Also for a mounted host staging into dispatch scratch.
                unlinkat(dst, name, AtFlags::empty())?;
                return Err(e);
            }
        }
        Err(e) => return Err(e.into()),
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum Level {
    Root,
    Leg,
    Runner,
    Project,
}

fn stream(name: &str) -> bool {
    let output = name
        .strip_prefix("stdout-")
        .or_else(|| name.strip_prefix("stderr-"))
        .and_then(|s| s.strip_suffix(".log"));
    // Node reports a test's console through its reporter rather than the
    // parent process's stdout and stderr on recent Node versions.
    let events = name.strip_prefix("events-").and_then(|s| {
        s.strip_suffix(".ndjson")
            .or_else(|| s.strip_suffix(".jsonl"))
    });
    output
        .or(events)
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

fn save(src: &OwnedFd, dst: &OwnedFd, level: Level, left: &mut usize) -> io::Result<()> {
    use Level::*;
    for entry in Dir::read_from(src)? {
        let entry = entry?;
        let Ok(name) = entry.file_name().to_str() else {
            continue;
        };
        if matches!(name, "." | "..") {
            continue;
        }
        *left = left
            .checked_sub(1)
            .ok_or_else(|| io::Error::other("run log entry limit"))?;
        let next = match (level, name) {
            (Root, "repository" | "here" | "ignored") => Leg,
            (Root | Leg, "node-test" | "jest" | "pytest") => Runner,
            (Runner, _) => Project,
            (Root | Leg, "vitest.log" | "report.json" | "out" | "err") => {
                transfer(src, dst, name)?;
                continue;
            }
            (Project, _) if name == "run.json" || stream(name) => {
                transfer(src, dst, name)?;
                continue;
            }
            _ => continue,
        };
        if FileType::from_raw_mode(statat(src, name, AtFlags::SYMLINK_NOFOLLOW)?.st_mode)
            == FileType::Directory
        {
            let child = openat(src, name, DIR, Mode::empty())?;
            save(&child, &private(dst, name, true)?, next, left)?;
        }
    }
    Ok(())
}

impl RunLogs {
    /// A mounted JS host writes inside the container's separate log mount.
    pub(in crate::assembly) fn stage(&self, path: &Path) -> io::Result<()> {
        let dst = open(path, DIR, Mode::empty())?;
        save(&self.dir, &dst, Level::Root, &mut 8192)
    }
}

/// A new private run directory, held across retries of the result write.
/// Dropping an unfinished archive removes its partial output immediately.
pub struct RunArchive {
    path: PathBuf,
    runs: OwnedFd,
    dir: OwnedFd,
    source: OwnedFd,
    saved: bool,
}

impl RunArchive {
    fn reserve(store: &Path, id: &str, source: &OwnedFd) -> io::Result<Self> {
        let parent = open(store, DIR, Mode::empty())?;
        let runs = private(&parent, "runs", false)?;
        let source = source.try_clone()?;
        let dir = private(&runs, id, true)?;
        Ok(Self {
            path: store.join("runs").join(id),
            runs,
            dir,
            source,
            saved: false,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Only after the result is durable, before its acknowledgement.
    pub fn finish(mut self) -> io::Result<()> {
        save(&self.source, &self.dir, Level::Root, &mut 8192)?;
        self.saved = true;
        Ok(())
    }

    fn discard(&self) -> io::Result<()> {
        clear(&self.dir, 16, &mut 8192)?;
        let name = self.path.file_name().unwrap();
        let own = fstat(&self.dir)?;
        let current = statat(&self.runs, name, AtFlags::SYMLINK_NOFOLLOW)?;
        if (own.st_dev, own.st_ino) != (current.st_dev, current.st_ino) {
            return Err(io::Error::other("run archive replaced"));
        }
        Ok(unlinkat(&self.runs, name, AtFlags::REMOVEDIR)?)
    }
}

impl Drop for RunArchive {
    fn drop(&mut self) {
        if !self.saved
            && let Err(e) = self.discard()
        {
            eprintln!("squeal: discarding {}: {e}", self.path.display());
        }
    }
}

impl WorktreeEngine {
    /// Reserve the path only. Filling the disk with a log before committing
    /// the result can lose the result itself (032-1131).
    pub fn reserve_archive(&self, store: &Path) -> io::Result<RunArchive> {
        let run = self
            .pending_run()
            .ok_or_else(|| io::Error::other("no pending run"))?;
        RunArchive::reserve(store, &run.batch.run.run_id, &self.flights[0].logs.dir)
    }
}

#[test]
fn a_split_log_keeps_streams_not_graphs_or_links_and_never_adopts_an_old_run() {
    use std::{fs, os::unix::fs::symlink};
    let root = RunLogs::create(&std::env::temp_dir()).unwrap();
    let leg = root.path.join("here/node-test/app");
    fs::create_dir_all(&leg).unwrap();
    fs::write(leg.join("stdout-0.log"), "out").unwrap();
    fs::write(leg.join("graph-0.json"), "graph").unwrap();
    fs::hard_link(leg.join("graph-0.json"), leg.join("stderr-0.log")).unwrap();
    symlink("graph-0.json", leg.join("run.json")).unwrap();
    symlink("here", root.path.join("repository")).unwrap();
    let original = leg.join("stdout-0.log").metadata().unwrap();
    let dst = private(&root.dir, "archived", true).unwrap();
    save(&root.dir, &dst, Level::Root, &mut 8192).unwrap();
    let kept = root.path.join("archived/here/node-test/app");
    assert_eq!(
        fs::read_to_string(kept.join("stdout-0.log")).unwrap(),
        "out"
    );
    let saved = kept.join("stdout-0.log").metadata().unwrap();
    assert_eq!(saved.ino(), original.ino(), "do not duplicate the log");
    assert_eq!(saved.mode() & 0o777, 0o600);
    assert_eq!(fs::read_dir(kept).unwrap().count(), 1);
    assert!(!root.path.join("archived/repository").exists());
    assert!(private(&root.dir, "archived", true).is_err());
    assert!(private(&root.dir, "repository", false).is_err());
    assert!(private(&root.dir, "../escape", true).is_err());
    root.cleanup().unwrap();
}


#[test]
fn a_failed_transfer_removes_only_its_new_run_directory() {
    use std::fs;
    let root = RunLogs::create(&std::env::temp_dir()).unwrap();
    let reserve = || RunArchive::reserve(&root.path, "run-id", &root.dir).unwrap();
    let prior = reserve();
    let path = prior.path().to_owned();
    drop(prior); // The result transaction was abandoned.
    assert!(!path.exists());

    let archive = reserve();
    fs::write(root.path.join("vitest.log"), "out").unwrap();
    // Publication fails after the log has moved to .saving.
    fs::create_dir(path.join("vitest.log")).unwrap();
    let other = root.path.join("runs/other");
    fs::create_dir(&other).unwrap();
    assert!(archive.finish().is_err());
    assert!(!root.path.join("vitest.log").exists());
    assert!(!path.exists());
    assert!(other.exists());
    root.cleanup().unwrap();
}
