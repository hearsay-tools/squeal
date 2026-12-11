//! `kill(pid, 0)`: whether a signal could reach `pid`, as `process.kill(pid, 0)` asks.

/// The signal could be sent, or the process exists and refused it (`EPERM`).
#[cfg(all(unix, not(target_os = "linux")))]
#[allow(unsafe_code)] // One libc call with plain integer arguments.
pub fn reaches(pid: i32) -> bool {
    // SAFETY: `kill` with signal 0 sends nothing; it reads no memory of this process.
    let sent = unsafe { libc::kill(pid, 0) };
    sent == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Linux reads `/proc` instead (`markedPid`), so nothing asks; any other target has no `kill`.
#[cfg(not(all(unix, not(target_os = "linux"))))]
pub fn reaches(_pid: i32) -> bool {
    false
}
