//! 032-876: the host's process list also shows the processes in containers, and
//! the runtime starts them. One decision for the refusal and for the stop.
//! Nothing in a container is ever stopped: a process there refuses the switch
//! or, when it is another installation at work in another repository, counts
//! for nothing. What cannot be read is an error, and that refuses. Mirrors
//! install.sh.
mod entries;
use super::Result;
pub(super) use entries::Entries;
use std::{
    collections::BTreeSet,
    ffi::OsStr,
    fs, io,
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
};

/// The container that a daemon's own child runs a command in. The daemon holds
/// its runner host there by it, and removes the container when it stops.
pub(super) fn entered(argv: &[String]) -> Option<String> {
    let at = argv
        .windows(2)
        .position(|w| w[0] == "exec" && w[1] == "--interactive")?;
    argv.get(at + 2).filter(|id| is_id(id)).cloned()
}

fn is_id(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The container of a process, empty when it has no id. None for a process
/// beside this one. Always on macOS: its containers run in a virtual machine.
/// A session's sandbox and a service with a `/tmp` of its own have a mount
/// namespace too. They are beside this one when its root is theirs and each
/// path they were started with is the same file for both.
///
/// The kernel hides the files of a process with another group, also from its
/// own user: a container's user that its image does not know has group 0. Its
/// command line, cgroup and mounts stay readable. Equal mounts are one mount
/// namespace.
pub(super) fn of(pid: i64) -> Result<Option<String>> {
    if !cfg!(target_os = "linux") {
        return Ok(None);
    }
    let proc = PathBuf::from(format!("/proc/{pid}"));
    let ours = Path::new("/proc/self");
    let space = |of: &Path| fs::read_link(of.join("ns/mnt"));
    let same = || Ok(space(&proc)? == space(ours)? || beside(&proc)?);
    let info = |of: &Path| fs::read(of.join("mountinfo"));
    if match same() {
        Err(e) if hidden(&e) => info(&proc)? == info(ours)?,
        known => known?,
    } {
        return Ok(None);
    }
    let cgroup = fs::read_to_string(proc.join("cgroup"))?;
    Ok(Some(id_in(&cgroup).unwrap_or_default()))
}

pub(super) fn hidden(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::PermissionDenied
}

/// Whether the kernel hides the files of a process from us.
pub(super) fn unseen(pid: i64) -> bool {
    fs::read_link(format!("/proc/{pid}/root")).is_err_and(|e| hidden(&e))
}

fn beside(proc: &Path) -> io::Result<bool> {
    let seen = Seen(proc.join("root"));
    let command = fs::read(proc.join("cmdline"))?;
    let args = command.split(|b| *b == 0);
    let args = args.map(|a| PathBuf::from(OsStr::from_bytes(a)));
    let paths = [PathBuf::from("/"), fs::read_link(proc.join("cwd"))?];
    for path in paths.into_iter().chain(args.filter(|a| a.is_absolute())) {
        if ours(&path)? != seen.stat(&path)? {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) fn name(id: &str) -> String {
    match id.get(..12) {
        Some(short) => format!("in container {short}"),
        None => "in another container or sandbox".into(),
    }
}

fn id_in(cgroup: &str) -> Option<String> {
    let mut words = cgroup.split(|c: char| !c.is_ascii_hexdigit());
    words.find(|w| is_id(w)).map(str::to_owned)
}

/// Whether a process in a container is another installation at work in another
/// repository. The same path there says nothing. A repository that lies on
/// anything but the container's own disk is a folder of this host.
pub(super) fn foreign(pid: i64, program: &Path) -> Result<bool> {
    match elsewhere(pid, program) {
        Err(e) if e.downcast_ref().is_some_and(hidden) => alone(pid),
        known => known,
    }
}

/// Whether a container has a disk of its own and nothing else but what its
/// runtime mounts. No file of this host can be in use there.
fn alone(pid: i64) -> Result<bool> {
    let info = |of: &str| fs::read_to_string(format!("/proc/{of}/mountinfo"));
    let (theirs, ours) = (info(&pid.to_string())?, info("self")?);
    let (disks, own) = (disks(&theirs), disks(&ours));
    Ok(of(pid)?.is_some_and(|id| !id.is_empty())
        && !disks.is_empty()
        && disks.is_disjoint(&own)
        && mounts(&theirs).iter().all(|m| of_the_runtime(m)))
}

/// The devices mounted at the root.
fn disks(info: &str) -> BTreeSet<&str> {
    let fields = info.lines().map(|l| l.split(' ').collect::<Vec<_>>());
    let roots = fields.filter(|f| f.get(4) == Some(&"/"));
    roots.map(|f| f[2]).collect()
}

fn of_the_runtime(mount: &Path) -> bool {
    ["/proc", "/sys", "/dev"]
        .iter()
        .any(|dir| mount.starts_with(dir))
        || [
            "/etc/hosts",
            "/etc/hostname",
            "/etc/resolv.conf",
            "/run/.containerenv",
            "/run/secrets",
            "/run/podman-init",
            "/sbin/docker-init",
            "/usr/sbin/docker-init",
        ]
        .iter()
        .any(|file| mount == Path::new(file))
}

fn elsewhere(pid: i64, program: &Path) -> Result<bool> {
    let proc = PathBuf::from(format!("/proc/{pid}"));
    let seen = Seen(proc.join("root"));
    let unknown = || format!("cannot tell what the Squeal process {pid} in a container works on");
    let program = fs::read_link(proc.join("cwd"))?.join(program);
    let here = ours(&program)?;
    let there = seen.stat(&program)?;
    if here.is_none() && there.is_none() {
        return Err(unknown().into());
    }
    if here.is_some() && here == there {
        return Ok(false);
    }
    let disk = seen.stat(Path::new("/"))?.ok_or_else(unknown)?.0;
    let mounts = mounts(&fs::read_to_string(proc.join("mountinfo"))?);
    let works = seen.repositories(&proc)?;
    if works.is_empty() {
        return Err(unknown().into());
    }
    for common in works {
        let dir = seen.stat(&common)?.ok_or_else(unknown)?;
        if ours(&common)? == Some(dir)
            || dir.0 != disk
            || mounts.iter().any(|m| common.starts_with(m))
        {
            return Ok(false);
        }
    }
    Ok(true)
}

type File = (u64, u64);

fn stat(path: &Path) -> io::Result<Option<File>> {
    match fs::metadata(path) {
        Ok(m) => Ok(Some((m.dev(), m.ino()))),
        Err(e) if matches!(e.raw_os_error(), Some(libc::ENOENT | libc::ENOTDIR)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// A file of this machine. Where we may not look, nothing is ours.
fn ours(path: &Path) -> io::Result<Option<File>> {
    match stat(path) {
        Err(e) if hidden(&e) => Ok(None),
        known => known,
    }
}

/// Everything mounted below the root. Such a folder is not the container's own.
fn mounts(info: &str) -> Vec<PathBuf> {
    let points = info.lines().filter_map(|l| l.split(' ').nth(4));
    points
        .map(unescape)
        .filter(|p| p != Path::new("/"))
        .collect()
}

fn unescape(p: &str) -> PathBuf {
    let escaped = [
        ("\\040", " "),
        ("\\011", "\t"),
        ("\\012", "\n"),
        ("\\134", "\\"),
    ];
    let plain = |p: String, (from, to): (&str, &str)| p.replace(from, to);
    PathBuf::from(escaped.into_iter().fold(p.to_owned(), plain))
}

/// The files of a process by its own paths.
struct Seen(PathBuf);
impl Seen {
    fn at(&self, path: &Path) -> PathBuf {
        self.0.join(path.strip_prefix("/").unwrap_or(path))
    }
    fn stat(&self, path: &Path) -> io::Result<Option<File>> {
        stat(&self.at(path))
    }
    /// The Git folders it works in: those whose Squeal files it has open, and
    /// that of its directory.
    fn repositories(&self, proc: &Path) -> Result<BTreeSet<PathBuf>> {
        let mut found = BTreeSet::new();
        for fd in fs::read_dir(proc.join("fd"))? {
            match fs::read_link(fd?.path()) {
                Ok(path) => found.extend(served(&path)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e.into()),
            }
        }
        for dir in fs::read_link(proc.join("cwd"))?.ancestors() {
            let git = dir.join(".git");
            if self.stat(&git)?.is_none() {
                continue;
            }
            found.insert(if self.at(&git).is_dir() {
                git
            } else {
                self.common(dir, &git)?
            });
            break;
        }
        Ok(found)
    }
    /// The common Git folder of a linked worktree.
    fn common(&self, dir: &Path, git: &Path) -> Result<PathBuf> {
        let text = fs::read_to_string(self.at(git))?;
        let own = text.strip_prefix("gitdir: ").ok_or("no gitdir")?;
        let own = plain(&dir.join(own.trim_end()));
        let common = own.join("commondir");
        Ok(match self.stat(&common)? {
            Some(_) => plain(&own.join(fs::read_to_string(self.at(&common))?.trim())),
            None => own,
        })
    }
}

/// Without `.` and `..`, which `/proc/<pid>/root` would follow as well.
fn plain(path: &Path) -> PathBuf {
    use std::path::Component::*;
    path.components().fold(PathBuf::new(), |mut out, part| {
        match part {
            ParentDir => {
                out.pop();
            }
            CurDir => (),
            part => out.push(part),
        }
        out
    })
}

/// The Git folder of a Squeal store, or of a lock beside it.
fn served(path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    let dir = path.parent()?;
    let dir = if dir.ends_with("squeal/locks") && name.contains(".sqlite") {
        dir.parent()?
    } else {
        let store = ["store.sqlite", "code.sqlite", "lint.sqlite", "daemon-"];
        (dir.ends_with("squeal") && store.iter().any(|s| name.starts_with(s))).then_some(dir)?
    };
    dir.parent().map(Path::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "2c9bc5964a0a0c1e7218784e131a98dbc74462654925b1ad178074b04ccd2f06";

    #[test]
    fn a_container_is_named_by_its_whole_id() {
        for line in [
            format!("0::/system.slice/docker-{ID}.scope\n"),
            format!("12:pids:/docker/{ID}\n0::/\n"),
            format!("0::/user.slice/libpod-{ID}.scope/container\n"),
        ] {
            assert_eq!(id_in(&line).as_deref(), Some(ID), "{line}");
        }
        assert_eq!(
            id_in("0::/user.slice/user-1000.slice/session-3.scope\n"),
            None
        );
        assert_eq!(id_in(&format!("0::/x-{ID}0.scope")), None);
        let argv = |id: &str| ["docker", "exec", "--interactive", id, "node"].map(str::to_owned);
        assert_eq!(entered(&argv(ID)).as_deref(), Some(ID));
        assert_eq!(entered(&argv("name")), None);
        assert_eq!(entered(&argv(ID)[..3]), None);
    }
    #[test]
    fn a_process_beside_this_one_is_in_no_container() {
        assert_eq!(of(i64::from(std::process::id())).unwrap(), None);
    }
    #[test]
    fn a_repository_is_found_by_its_open_store_and_its_mount() {
        let common = Some(PathBuf::from("/my app/.git"));
        for name in [
            "locks/0123.sqlite",
            "store.sqlite-wal",
            "daemon-lifetime.lock",
        ] {
            let path = Path::new("/my app/.git/squeal").join(name);
            assert_eq!(served(&path), common, "{name}");
        }
        assert_eq!(served(Path::new("/run/user/1/squeal/permits.lock")), None);
        let info = "1 0 0:50 / / rw - overlay o rw\n2 1 8:1 /a /my\\040app rw - ext4 d rw\n";
        assert_eq!(mounts(info), [PathBuf::from("/my app")]);
        assert_eq!(
            plain(Path::new("/r/.git/worktrees/w/../..")),
            Path::new("/r/.git")
        );
    }
    /// A linked worktree beside its repository, read below another root.
    #[test]
    fn a_linked_worktree_works_in_the_common_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let own = tmp.path().join("r/.git/worktrees/w");
        fs::create_dir_all(&own).unwrap();
        fs::write(own.join("commondir"), "../..\n").unwrap();
        fs::create_dir(tmp.path().join("w")).unwrap();
        fs::write(tmp.path().join("w/.git"), "gitdir: /r/.git/worktrees/w\n").unwrap();
        let seen = Seen(tmp.path().into());
        let common = seen.common(Path::new("/w"), Path::new("/w/.git")).unwrap();
        assert_eq!(common, Path::new("/r/.git"));
    }
}
