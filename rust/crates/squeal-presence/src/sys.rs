//! The crate's calls into libc, each with plain integer arguments or an out-parameter it owns:
//! `kill(pid, 0)`, the real uid, and the load average where `/proc/loadavg` does not give it.

/// `process.kill(pid, 0)` succeeds, or the process exists and refused it (`EPERM`). The one
/// `kill(pid, 0)` path: `markedPid` off Linux and `pidRuns` everywhere.
#[cfg(unix)]
#[allow(unsafe_code)] // One libc call with plain integer arguments.
pub fn reaches(pid: i32) -> bool {
    // SAFETY: `kill` with signal 0 sends nothing; it reads no memory of this process.
    let sent = unsafe { libc::kill(pid, 0) };
    sent == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// No `kill` off Unix.
#[cfg(not(unix))]
pub fn reaches(_pid: i32) -> bool {
    false
}

/// `process.getuid()`, the real uid (`currentUid`).
#[cfg(unix)]
#[allow(unsafe_code)] // One libc call without arguments.
pub fn uid() -> u32 {
    // SAFETY: `getuid` takes nothing, always succeeds and touches no memory.
    unsafe { libc::getuid() }
}

/// `currentUid` where `process.getuid` is missing (Windows).
#[cfg(not(unix))]
pub fn uid() -> u32 {
    0
}

/// `sysinfo`'s one-minute load, `loads[0] / 65536`, libuv's fallback after `/proc/loadavg`.
#[cfg(target_os = "linux")]
#[allow(unsafe_code)] // One libc call filling a struct this function owns.
pub fn sysinfo_load() -> Option<f64> {
    // SAFETY: `sysinfo` is plain old data; zeroed is a valid value, and the call only writes it.
    let mut info: libc::sysinfo = unsafe { std::mem::zeroed() };
    // SAFETY: `info` is a valid, writable `struct sysinfo`.
    let read = unsafe { libc::sysinfo(&mut info) };
    (read == 0).then(|| info.loads[0] as f64 / 65536.0)
}

/// `getloadavg`'s one-minute average: the `vm.loadavg` sysctl libuv reads on macOS and the BSDs.
#[cfg(all(unix, not(target_os = "linux")))]
#[allow(unsafe_code)] // One libc call filling an array this function owns.
pub fn getloadavg() -> Option<f64> {
    let mut avg = [0.0f64; 3];
    // SAFETY: `avg` holds 3 doubles, the count passed.
    let n = unsafe { libc::getloadavg(avg.as_mut_ptr(), 3) };
    (n >= 1).then_some(avg[0])
}
