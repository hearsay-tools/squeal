//! 032-1131. The files read by `why` outlive the runner's scratch. No
//! reporter, late child or remote machine gets a path into the store.
use super::*;
use crate::assembly::WorktreeEngine;
use rustix::fs::mkdirat;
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

// Pin a single regular file. Do not follow links, change a runner's inode,
// wait on pipes or chase a child still appending after the run ended.
fn copy(src: &OwnedFd, dst: &OwnedFd, name: &str) -> io::Result<()> {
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
    io::copy(&mut file.take(meta.len()), &mut output(dst, name)?)?;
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
                copy(src, dst, name)?;
                continue;
            }
            (Project, _) if name == "run.json" || stream(name) => {
                copy(src, dst, name)?;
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

impl WorktreeEngine {
    /// Once, before journaling the pending result. The store is live and
    /// validated by the caller. A retry of the transaction reuses the path.
    pub fn archive_run(&self, store: &Path) -> io::Result<PathBuf> {
        let run = self
            .pending_run()
            .ok_or_else(|| io::Error::other("no pending run"))?;
        let id = &run.batch.run.run_id;
        let parent = open(store, DIR, Mode::empty())?;
        let runs = private(&parent, "runs", false)?;
        let dst = private(&runs, id, true)?;
        let logs = &self.flights[0].logs;
        save(&logs.dir, &dst, Level::Root, &mut 8192)?;
        Ok(store.join("runs").join(id))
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
    let dst = private(&root.dir, "archived", true).unwrap();
    save(&root.dir, &dst, Level::Root, &mut 8192).unwrap();
    let kept = root.path.join("archived/here/node-test/app");
    assert_eq!(
        fs::read_to_string(kept.join("stdout-0.log")).unwrap(),
        "out"
    );
    assert_eq!(fs::read_dir(kept).unwrap().count(), 1);
    assert!(!root.path.join("archived/repository").exists());
    assert!(private(&root.dir, "archived", true).is_err());
    assert!(private(&root.dir, "repository", false).is_err());
    assert!(private(&root.dir, "../escape", true).is_err());
    root.cleanup().unwrap();
}
