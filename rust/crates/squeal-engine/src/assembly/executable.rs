//! The node:test adapter remembers its first good project probe for the life
//! of the host. These observations bound that lifetime; none enter a key.
use super::*;
use rustix::fs::{Access, access};
use std::{ffi::OsStr, fs::Metadata, os::unix::fs::MetadataExt, path::Component};

#[derive(PartialEq, Eq)]
pub(super) struct Executable {
    command: PathBuf,
    link: Option<Stamp>,
    target: Stamp,
}

#[derive(PartialEq, Eq)]
struct Stamp {
    dev: u64,
    inode: u64,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

fn stamp(m: &Metadata) -> Stamp {
    Stamp {
        dev: m.dev(),
        inode: m.ino(),
        size: m.size(),
        modified: (m.mtime(), m.mtime_nsec()),
        changed: (m.ctime(), m.ctime_nsec()),
    }
}

fn executable(command: PathBuf) -> io::Result<Executable> {
    let entry = command.symlink_metadata()?;
    let (link, target) = if entry.is_symlink() {
        (Some(stamp(&entry)), command.metadata()?)
    } else {
        (None, entry)
    };
    if !target.is_file() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    access(&command, Access::EXEC_OK)?;
    Ok(Executable {
        command,
        link,
        target: stamp(&target),
    })
}

fn string(v: &Value) -> io::Result<&str> {
    v.as_str()
        .ok_or_else(|| io::Error::other("invalid project executable setting"))
}

fn resolve(env: &WorktreeEnv, project: &Value) -> io::Result<Executable> {
    // projectCwd uses path.resolve (lexical); the command itself is passed
    // straight to exec, so keep its `..` and follow links on disk.
    let mut cwd = env.root().to_owned();
    if let Some(dir) = project.get("cwd") {
        for part in Path::new(string(dir)?).components() {
            match part {
                Component::ParentDir => {
                    cwd.pop();
                }
                _ => cwd.push(part),
            }
        }
    }
    let node = project
        .get("node")
        .map(string)
        .transpose()?
        .unwrap_or("node");
    if node.contains('/') {
        return executable(cwd.join(node));
    }
    // projectEnv overlays the host environment, including an empty PATH.
    let path = match project["env"].get("PATH") {
        Some(value) => string(value)?,
        None => env
            .vars()
            .get(OsStr::new("PATH"))
            .and_then(|v| v.to_str())
            .ok_or_else(|| io::Error::other("need an explicit UTF-8 PATH"))?,
    };
    for dir in std::env::split_paths(path) {
        match executable(cwd.join(dir).join(node)) {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound
                        | io::ErrorKind::NotADirectory
                        | io::ErrorKind::PermissionDenied
                ) =>
            {
                continue;
            }
            result => return result,
        }
    }
    Err(io::ErrorKind::NotFound.into())
}

impl Config {
    pub(super) fn project_nodes(&self) -> io::Result<Vec<Executable>> {
        self.loaded
            .policy
            .get("nodeTest")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|project| {
                resolve(&self.effective, project).map_err(|e| {
                    io::Error::other(format!(
                        "cannot verify Node executable of project {:?}: {e}",
                        project["name"]
                    ))
                })
            })
            .collect()
    }
}

impl WorktreeEngine {
    /// A changed or unreadable command invalidates even a probe in progress.
    /// Latch through reverts and slow writes; never mutate a submitted batch.
    pub(super) fn check_project_nodes(&mut self) -> bool {
        if self.project_nodes.is_empty()
            || self
                .config
                .project_nodes()
                .is_ok_and(|nodes| nodes == self.project_nodes)
        {
            return true;
        }
        self.invalidate_hosts();
        false
    }

    pub(super) fn invalidate_hosts(&mut self) {
        self.restart = true;
        self.state = State::Dirty;
        if let Some(f) = &mut self.flight {
            f.bar_all = true;
        }
    }
}
