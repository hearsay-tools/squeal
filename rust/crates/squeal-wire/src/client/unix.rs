//! Only the parent pipe ends are nonblocking. Never join a blocked read or write
//! (another process may inherit any of the child's three descriptors).
#![allow(unsafe_code)]

use std::io;
use std::os::fd::AsRawFd;
use std::time::Duration;

pub(super) fn nonblocking(pipe: &impl AsRawFd) -> io::Result<()> {
    // SAFETY: the owner holds this open descriptor through both calls.
    let fd = pipe.as_raw_fd();
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(super) fn poll(read: &[i32], write: Option<i32>, timeout: Duration) -> io::Result<()> {
    let mut fds = [libc::pollfd {
        fd: -1,
        events: libc::POLLIN,
        revents: 0,
    }; 4];
    for (entry, &fd) in fds.iter_mut().zip(read) {
        entry.fd = fd;
    }
    if let Some(fd) = write {
        fds[3].fd = fd;
        fds[3].events = libc::POLLOUT;
    }
    let ms = timeout.as_millis().min(i32::MAX as u128) as i32;
    // SAFETY: poll borrows exactly the initialized array for the call.
    if unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, ms) } < 0 {
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::Interrupted {
            return Err(error);
        }
    }
    Ok(())
}

/// Snapshot before the host disappears: a server can detach from the group,
/// then be reparented on exit. Never signal a pid learned by observation.
pub(super) fn descendants(leader: i32, budget: Duration) -> Option<Vec<i32>> {
    let start = std::time::Instant::now();
    let mut pids = vec![leader];
    let mut next = 0;
    while next < pids.len() {
        if start.elapsed() >= budget {
            return None;
        }
        children(pids[next], &mut pids)?;
        next += 1;
    }
    Some(pids)
}

#[cfg(target_os = "linux")]
fn children(pid: i32, pids: &mut Vec<i32>) -> Option<()> {
    use std::fs;
    // One that has just ended has no children: they are init's by now.
    let ended = |e: &io::Error| {
        e.kind() == io::ErrorKind::NotFound || e.raw_os_error() == Some(libc::ESRCH)
    };
    let tasks = match fs::read_dir(format!("/proc/{pid}/task")) {
        Err(e) if ended(&e) => return Some(()),
        other => other.ok()?,
    };
    for task in tasks {
        let task_path = match task {
            Err(e) if ended(&e) => break,
            other => other.ok()?.path(),
        };
        let file = task_path.join("children");
        let contents = match fs::read_to_string(file) {
            Err(e) if ended(&e) && !task_path.exists() => continue,
            other => other.ok()?,
        };
        for child in contents.split_whitespace() {
            pids.push(child.parse().ok()?);
        }
    }
    Some(())
}

#[cfg(target_os = "macos")]
fn children(pid: i32, pids: &mut Vec<i32>) -> Option<()> {
    const PROC_PPID_ONLY: u32 = 6;
    let mut buf = [0i32; 1024];
    let size = std::mem::size_of_val(&buf) as i32;
    // SAFETY: __error is thread-local and the writable buffer spans size bytes.
    let bytes = unsafe {
        *libc::__error() = 0;
        let n = libc::proc_listpids(PROC_PPID_ONLY, pid as u32, buf.as_mut_ptr().cast(), size);
        if n < 0 || (n == 0 && *libc::__error() != 0) || n >= size {
            return None;
        }
        n as usize
    };
    pids.extend_from_slice(&buf[..bytes / size_of::<i32>()]);
    Some(())
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn children(_: i32, _: &mut Vec<i32>) -> Option<()> {
    None
}

pub(super) fn kill_group(child: &std::process::Child) {
    // SAFETY: the pump still owns the unreaped leader of this private group.
    unsafe { libc::killpg(child.id() as i32, libc::SIGKILL) };
}

pub(super) fn gone(pid: i32) -> bool {
    // SAFETY: signal zero only checks existence, including for a negative pgid.
    unsafe {
        libc::kill(pid, 0) == -1 && io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
    }
}

/// Best effort after a clean exit. Name one survivor without logging arguments.
pub(super) fn leftover(host: i64) -> Option<String> {
    let group = i32::try_from(host).ok()?;
    if group <= 1 || gone(-group) {
        return None;
    }
    let (pid, command) = member(group)?;
    Some(format!(
        "runner host {host} exited leaving PID {pid} ({command:?})"
    ))
}

/// The first that still runs. A dead one does not.
pub(super) fn left_of(tree: &[i32]) -> Option<String> {
    let pid = *tree.iter().find(|&&pid| !gone(pid) && !dead(pid))?;
    Some(format!("PID {pid} ({:?})", name(pid).unwrap_or_default()))
}

pub(super) fn left_of_group(group: i32) -> Option<String> {
    if gone(-group) {
        return None;
    }
    match member(group) {
        Some((pid, name)) => Some(format!("PID {pid} ({name:?})")),
        // Linux lists every member, so the rest are dead ones.
        None if std::path::Path::new("/proc/self/stat").exists() => None,
        None => Some(format!("a process of group {group}")),
    }
}

/// Every thread has begun to exit: it runs no more code and will be gone when
/// the kernel has freed its memory, or when init has collected it.
#[cfg(target_os = "linux")]
fn dead(pid: i32) -> bool {
    const PF_EXITING: u32 = 4;
    let exiting = |stat: &str| {
        // The name in parentheses can hold anything. After it: state, 5 ids, flags.
        let flags = stat.rsplit(')').next()?.split_whitespace().nth(6)?;
        Some(flags.parse::<u32>().ok()? & PF_EXITING != 0)
    };
    std::fs::read_dir(format!("/proc/{pid}/task")).is_ok_and(|mut tasks| {
        tasks.all(|task| {
            task.and_then(|t| std::fs::read_to_string(t.path().join("stat")))
                .is_ok_and(|stat| exiting(&stat) == Some(true))
        })
    })
}

#[cfg(not(target_os = "linux"))]
fn dead(_: i32) -> bool {
    false
}

#[cfg(target_os = "linux")]
fn name(pid: i32) -> Option<String> {
    let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    Some(name.trim_end().to_owned())
}

#[cfg(target_os = "linux")]
fn member(group: i32) -> Option<(i32, String)> {
    std::fs::read_dir("/proc").ok()?.find_map(|entry| {
        let entry = entry.ok()?;
        let pid = entry.file_name().to_str()?.parse().ok()?;
        // SAFETY: query only. The leader has already been reaped.
        if unsafe { libc::getpgid(pid) } != group || dead(pid) {
            return None;
        }
        Some((pid, name(pid)?))
    })
}

#[cfg(target_os = "macos")]
fn member(group: i32) -> Option<(i32, String)> {
    const PROC_PGRP_ONLY: u32 = 2;
    let mut pids = [0i32; 16];
    let size = std::mem::size_of_val(&pids) as i32;
    // SAFETY: the writable buffer spans the byte count passed to libproc.
    let n = unsafe {
        libc::proc_listpids(PROC_PGRP_ONLY, group as u32, pids.as_mut_ptr().cast(), size)
    };
    (n > 0)
        .then_some(pids[0])
        .and_then(|pid| Some((pid, name(pid)?)))
}

#[cfg(target_os = "macos")]
fn name(pid: i32) -> Option<String> {
    let mut name = [0u8; 256];
    // SAFETY: the writable buffer spans the byte count passed to libproc.
    let n = unsafe { libc::proc_name(pid, name.as_mut_ptr().cast(), name.len() as u32) };
    (n > 0).then(|| String::from_utf8_lossy(&name[..n as usize]).into_owned())
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn member(_: i32) -> Option<(i32, String)> {
    None
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn name(_: i32) -> Option<String> {
    None
}
