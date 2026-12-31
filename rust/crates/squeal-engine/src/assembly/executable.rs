//! The node:test adapter remembers its first good project probe for the life
//! of the host, and a Vitest or a Jest host is a process of the session's Node
//! (032-1274). These observations bound that lifetime; none enter a key.
use super::*;
use rustix::fs::{Access, Mode, OFlags, access, open};
use std::{
    ffi::OsStr,
    fs::{File, Metadata},
    io::Read,
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::Component,
};

#[derive(PartialEq, Eq)]
pub(super) struct Executable {
    command: PathBuf,
    entry: Option<Entry>,
}

#[derive(PartialEq, Eq)]
struct Entry {
    link: Option<Stamp>,
    target: Stamp,
}

#[derive(PartialEq, Eq)]
pub(super) struct Stamp {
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

/// The file that a Node runs which told its own id. The command that started it
/// can be a starter, which chooses anew each time and looks the same
/// (032-1264). None for a host without a process, which has the id of this one,
/// and where the system does not say it.
pub(super) fn running(pid: i64) -> Option<Stamp> {
    if pid == i64::from(std::process::id()) {
        return None;
    }
    let file = std::fs::metadata(format!("/proc/{pid}/exe")).ok()?;
    Some(stamp(&file))
}

fn executable(command: &Path) -> io::Result<Entry> {
    let entry = command.symlink_metadata()?;
    let (link, target) = if entry.is_symlink() {
        (Some(stamp(&entry)), command.metadata()?)
    } else {
        (None, entry)
    };
    if !target.is_file() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    access(command, Access::EXEC_OK)?;
    Ok(Entry {
        link,
        target: stamp(&target),
    })
}

// A permission check cannot select a winner. In particular exec can fall
// through an executable script whose interpreter is missing. Keep negative
// observations too: an earlier command or interpreter can become runnable.
fn candidate(command: &Path) -> io::Result<Option<Entry>> {
    match executable(command) {
        Ok(entry) => Ok(Some(entry)),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound
                    | io::ErrorKind::NotADirectory
                    | io::ErrorKind::PermissionDenied
            ) =>
        {
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

// Read a bounded header only during preparation. Polls and acknowledgements
// recheck metadata on the captured paths, never opening or spawning Node.
fn interpreter(command: &Path, target: &Stamp) -> io::Result<Option<PathBuf>> {
    let fd = open(
        command,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let file = File::from(fd);
    if stamp(&file.metadata()?) != *target {
        return Err(io::Error::other("executable changed while opening"));
    }
    let mut header = vec![];
    file.take(512).read_to_end(&mut header)?;
    let Some(line) = header.strip_prefix(b"#!") else {
        return Ok(None);
    };
    if header.len() == 512 && !line.contains(&b'\n') {
        return Err(io::Error::other("truncated interpreter line"));
    }
    let name = line
        .split(|b| *b == b'\n')
        .next()
        .unwrap()
        .split(|c| matches!(c, b' ' | b'\t'))
        .find(|part| !part.is_empty())
        .ok_or_else(|| io::Error::other("unsupported interpreter line"))?;
    Ok(Some(OsStr::from_bytes(name).into()))
}

fn capture(nodes: &mut Vec<Executable>, cwd: &Path, mut command: PathBuf) -> io::Result<bool> {
    for _ in 0..=5 {
        let entry = candidate(&command)?;
        let next = entry.as_ref().map(|e| interpreter(&command, &e.target));
        let available = entry.is_some();
        nodes.push(Executable { command, entry });
        let Some(next) = next.transpose()?.flatten() else {
            return Ok(available);
        };
        command = cwd.join(next);
    }
    Err(io::Error::other("too many script interpreters"))
}

fn string(v: &Value) -> io::Result<&str> {
    v.as_str()
        .ok_or_else(|| io::Error::other("invalid project executable setting"))
}

fn resolve(env: &WorktreeEnv, project: &Value, nodes: &mut Vec<Executable>) -> io::Result<()> {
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
        return capture(nodes, &cwd, cwd.join(node))?
            .then_some(())
            .ok_or(io::ErrorKind::NotFound.into());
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
    let mut available = false;
    for (i, dir) in std::env::split_paths(path).enumerate() {
        if i >= 256 {
            return Err(io::Error::other("too many PATH components"));
        }
        // Do not short circuit: any later candidate could be the one exec runs.
        available |= capture(nodes, &cwd, cwd.join(dir).join(node))?;
    }
    available
        .then_some(())
        .ok_or(io::ErrorKind::NotFound.into())
}

impl Config {
    pub(super) fn project_nodes(&self) -> (Vec<Executable>, Vec<(String, io::Error)>) {
        let mut nodes = Vec::new();
        let mut bad = Vec::new();
        for project in self
            .loaded
            .policy
            .get("nodeTest")
            .unwrap()
            .as_array()
            .unwrap()
        {
            if project.get("container").is_some() {
                continue;
            }
            let mut own = Vec::new();
            match self.project_node(project, &mut own) {
                Ok(()) => nodes.append(&mut own),
                Err(e) => bad.push((project["name"].as_str().unwrap_or_default().into(), e)),
            }
        }
        if self.hosts.iter().any(|spec| matches!(spec, Spec::Js(..))) {
            nodes.append(&mut self.session_programs());
        }
        (nodes, bad)
    }
    /// Is each `node` that a JS project starts now `program` itself?
    pub(super) fn nodes_are(&self, program: &Stamp) -> bool {
        let is = |nodes: &[Executable]| {
            let first = nodes.iter().find_map(|node| node.entry.as_ref());
            first.is_some_and(|entry| entry.target == *program)
        };
        let mut own = vec![];
        let session = self.effective.session_node().is_some_and(|node| {
            capture(&mut own, self.effective.root(), node.into()).is_ok() && is(&own)
        });
        let projects = self.loaded.policy.get("nodeTest").unwrap();
        session
            && projects.as_array().unwrap().iter().all(|project| {
                let mut own = vec![];
                self.project_node(project, &mut own).is_ok() && is(&own)
            })
    }
    /// Watched as far as it can be read. A host that does not start on it says
    /// so itself.
    pub(super) fn session_programs(&self) -> Vec<Executable> {
        let mut nodes = Vec::new();
        if let Some(node) = self.effective.session_node() {
            let _ = capture(&mut nodes, self.effective.root(), node.into());
        }
        nodes
    }
    pub(super) fn project_node(
        &self,
        project: &Value,
        nodes: &mut Vec<Executable>,
    ) -> io::Result<()> {
        resolve(&self.effective, project, nodes).map_err(|e| {
            io::Error::other(format!(
                "cannot verify its Node executable {}: {e}",
                project["node"].as_str().unwrap_or_default()
            ))
        })
    }
}

impl WorktreeEngine {
    /// A changed or unreadable command invalidates even a probe in progress.
    /// Latch through reverts and slow writes; never mutate a submitted batch.
    pub(super) fn check_project_nodes(&mut self) -> bool {
        if self
            .project_nodes
            .iter()
            .all(|node| candidate(&node.command).is_ok_and(|entry| entry == node.entry))
        {
            return true;
        }
        self.node_moved();
        false
    }

    /// Once for each move, and before the next listing: what is stored stands
    /// no longer, also for a command that asks no engine.
    pub(super) fn node_moved(&mut self) {
        if !self.restart {
            self.withdraw_next = true;
            self.reconcile();
        }
        self.invalidate_hosts();
    }

    pub(super) fn restart_hosts(&mut self) {
        self.restart = true;
        self.stands = None;
        self.state = State::Dirty;
    }

    pub(super) fn invalidate_hosts(&mut self) {
        self.restart_hosts();
        for f in self.flights.iter_mut() {
            f.bar_all = true;
        }
    }
}
