//! Installed by each executable that can serve a clone.
#![allow(unsafe_code)]

use std::io;
use std::ptr::null_mut;
use tikv_jemalloc_ctl as ctl;

#[doc(hidden)]
pub use tikv_jemallocator::Jemalloc;

/// Invoke exactly once at module scope in the daemon executable.
#[macro_export]
macro_rules! install_daemon_allocator {
    () => {
        #[global_allocator]
        static ALLOCATOR: $crate::allocator::Jemalloc = $crate::allocator::Jemalloc;

        // SAFETY: supply the prefixed jemalloc startup symbol exactly once
        // in this executable. A thin pointer to a static NUL-terminated
        // string, read by C before the first allocation (before main).
        #[allow(unsafe_code)]
        #[unsafe(export_name = "_rjem_malloc_conf")]
        static MALLOC_CONF: &u8 = if cfg!(target_os = "linux") {
            &c"background_thread:true,dirty_decay_ms:1000".to_bytes_with_nul()[0]
        } else {
            &c"dirty_decay_ms:1000".to_bytes_with_nul()[0]
        };
    };
}

/// SQLite, which is C, takes its memory from this allocator too. Call it at the
/// start of `main`: SQLite takes the setting only until its first use, and a
/// later call is an error.
#[cfg(target_os = "linux")]
pub fn for_sqlite() -> io::Result<()> {
    sqlite::install()
}

/// On macOS SQLite stays with the system allocator.
#[cfg(not(target_os = "linux"))]
pub fn for_sqlite() -> io::Result<()> {
    Ok(())
}

#[cfg(target_os = "linux")]
mod sqlite;

/// Current settings, not just the requested startup options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Controls {
    pub dirty_decay_ms: isize,
    pub background_thread: bool,
}

pub fn controls() -> Result<Controls, ctl::Error> {
    // SAFETY: arenas.dirty_decay_ms is a read/write ssize_t, no input buffer needed.
    let dirty_decay_ms = unsafe { ctl::raw::read::<isize>(b"arenas.dirty_decay_ms\0")? };
    #[cfg(target_os = "linux")]
    let background_thread = ctl::background_thread::read()?;
    #[cfg(not(target_os = "linux"))]
    let background_thread = false; // Apple does not support background threads.
    Ok(Controls {
        dirty_decay_ms,
        background_thread,
    })
}

/// After idle shrink, ask all arenas to purge unused dirty pages, including on macOS.
pub fn purge() -> io::Result<()> {
    // SAFETY: MALLCTL_ARENAS_ALL is 4096. This action takes neither input nor
    // output; even a zero-length write would supply a non-null newp and fail.
    let rc = unsafe {
        tikv_jemalloc_sys::mallctl(
            c"arena.4096.purge".as_ptr(),
            null_mut(),
            null_mut(),
            null_mut(),
            0,
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(rc))
    }
}
