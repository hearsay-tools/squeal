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
    let tasks = fs::read_dir(format!("/proc/{pid}/task")).ok()?;
    for task in tasks {
        let task_path = task.ok()?.path();
        let file = task_path.join("children");
        let contents = match fs::read_to_string(file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound && !task_path.exists() => continue,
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

#[cfg(target_os = "linux")]
fn member(group: i32) -> Option<(i32, String)> {
    std::fs::read_dir("/proc").ok()?.find_map(|entry| {
        let entry = entry.ok()?;
        let pid = entry.file_name().to_str()?.parse().ok()?;
        // SAFETY: query only. The leader has already been reaped.
        if unsafe { libc::getpgid(pid) } != group {
            return None;
        }
        let name = std::fs::read_to_string(entry.path().join("comm")).ok()?;
        Some((pid, name.trim_end().to_owned()))
    })
}

#[cfg(target_os = "macos")]
fn member(group: i32) -> Option<(i32, String)> {
    const PROC_PGRP_ONLY: u32 = 2;
    let mut pids = [0i32; 16];
    let size = std::mem::size_of_val(&pids) as i32;
    let mut name = [0u8; 256];
    // SAFETY: both writable buffers span the byte counts passed to libproc.
    unsafe {
        if libc::proc_listpids(PROC_PGRP_ONLY, group as u32, pids.as_mut_ptr().cast(), size) <= 0 {
            return None;
        }
        let n = libc::proc_name(pids[0], name.as_mut_ptr().cast(), name.len() as u32);
        (n > 0).then(|| {
            (
                pids[0],
                String::from_utf8_lossy(&name[..n as usize]).into_owned(),
            )
        })
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn member(_: i32) -> Option<(i32, String)> {
    None
}
