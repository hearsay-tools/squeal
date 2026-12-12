//! The crate's calls into libc, each with plain integer arguments or an out-parameter it owns:
//! `kill(pid, 0)`, the real uid and password database home, `access(W_OK | X_OK)`, and the load
//! average where `/proc/loadavg` does not give it.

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

/// `os.homedir()` where `HOME` is unset or empty: libuv's `uv_os_homedir` then reads the
/// password database; `""` when it has no entry.
#[allow(unsafe_code)] // `getpwuid_r` into buffers this function owns.
#[cfg(unix)]
pub fn home_dir() -> String {
    let mut buffer = vec![0_u8; 4096];
    // SAFETY: `passwd` is plain old data; zeroed is a valid value, and the call only writes it.
    let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
    let mut found: *mut libc::passwd = std::ptr::null_mut();
    // SAFETY: every pointer is to memory owned here and valid for the call; `buffer`'s length
    // is the one passed.
    let failed = unsafe {
        libc::getpwuid_r(
            uid(),
            &mut entry,
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            &mut found,
        )
    };
    if failed != 0 || found.is_null() || entry.pw_dir.is_null() {
        return String::new();
    }
    // SAFETY: `pw_dir` points into `buffer`, a NUL-terminated string `getpwuid_r` wrote.
    let dir = unsafe { std::ffi::CStr::from_ptr(entry.pw_dir) };
    dir.to_string_lossy().into_owned()
}

/// No password database off Unix.
#[cfg(not(unix))]
pub fn home_dir() -> String {
    String::new()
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

/// `access(path, W_OK | X_OK)`: this process may make an entry in the directory `path` (its
/// mode, groups, ACLs, a read-only file system and root all as the kernel decides them). A path
/// with a NUL byte names nothing: false.
#[cfg(unix)]
#[allow(unsafe_code)] // One libc call reading a NUL-terminated string this function owns.
pub fn can_write_and_search(path: &std::path::Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(text) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `text` is a valid NUL-terminated string that outlives the call, which only reads it.
    unsafe { libc::access(text.as_ptr(), libc::W_OK | libc::X_OK) == 0 }
}

/// Off Unix no permission bits are read.
#[cfg(not(unix))]
pub fn can_write_and_search(_path: &std::path::Path) -> bool {
    true
}
