//! `Instant` exposes no shared epoch. Read the corresponding OS clock directly
//! (Rust 1.100.1: CLOCK_MONOTONIC on Linux, CLOCK_UPTIME_RAW on Darwin).
//! The daemon's rustix features do not expose time or Darwin sysctlbyname.
#![allow(unsafe_code)]

use super::{Domain, invalid};
use std::io::{Error, Result};

pub(super) fn tick_ns() -> Result<u64> {
    #[cfg(target_os = "linux")]
    let clock = libc::CLOCK_MONOTONIC;
    #[cfg(target_os = "macos")]
    let clock = libc::CLOCK_UPTIME_RAW;
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: a valid clock id and exclusive writable timespec for this call.
    if unsafe { libc::clock_gettime(clock, &mut time) } != 0 {
        return Err(Error::last_os_error());
    }
    ticks(time.tv_sec, time.tv_nsec)
}

fn ticks(seconds: i64, nanos: i64) -> Result<u64> {
    if !(0..1_000_000_000).contains(&nanos) {
        return Err(invalid());
    }
    u64::try_from(seconds)
        .ok()
        .and_then(|s| s.checked_mul(1_000_000_000))
        .and_then(|ns| ns.checked_add(nanos as u64))
        .filter(|&ns| ns != 0)
        .ok_or_else(invalid)
}

#[cfg(target_os = "linux")]
pub(super) fn domain() -> Result<Domain> {
    use std::fs::{File, metadata};
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;

    // Trusted procfs. Require time namespace evidence even on older kernels;
    // no assumption that a container shares the host's monotonic offset.
    let ns = metadata("/proc/thread-self/ns/time")?;
    if ns.ino() == 0 || ns.dev() == 0 {
        return Err(invalid());
    }
    let mut text = Vec::new();
    File::open("/proc/sys/kernel/random/boot_id")?
        .take(38)
        .read_to_end(&mut text)?;
    Ok(Domain {
        boot: uuid(text.strip_suffix(b"\n").ok_or_else(invalid)?)?,
        dev: ns.dev(),
        ino: ns.ino(),
    })
}

#[cfg(target_os = "macos")]
pub(super) fn domain() -> Result<Domain> {
    let mut text = [0u8; 37];
    let mut len = text.len();
    // SAFETY: static NUL-terminated name, exclusive output buffer and length,
    // null newp with zero length for a read-only query.
    if unsafe {
        libc::sysctlbyname(
            c"kern.bootsessionuuid".as_ptr(),
            text.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    } != 0
    {
        return Err(Error::last_os_error());
    }
    if len != text.len() || text[36] != 0 {
        return Err(invalid());
    }
    Ok(Domain {
        boot: uuid(&text[..36])?,
        dev: 0,
        ino: 0,
    })
}

fn uuid(text: &[u8]) -> Result<[u8; 16]> {
    let mut bytes = [0; 16];
    if text.len() != 36 {
        return Err(invalid());
    }
    let mut digits = 0;
    for (i, &b) in text.iter().enumerate() {
        if matches!(i, 8 | 13 | 18 | 23) {
            if b != b'-' {
                return Err(invalid());
            }
        } else {
            let n = char::from(b).to_digit(16).ok_or_else(invalid)? as u8;
            bytes[digits / 2] = bytes[digits / 2] << 4 | n;
            digits += 1;
        }
    }
    if bytes == [0; 16] {
        return Err(invalid());
    }
    Ok(bytes)
}
