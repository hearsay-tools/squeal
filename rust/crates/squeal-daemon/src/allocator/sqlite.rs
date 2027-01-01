//! 032-1390. In the static Linux build the C library is musl. Its allocator maps
//! and unmaps memory for page-sized requests again and again, and that was half
//! of the time of the thread that writes the main store.
use rusqlite::ffi;
use std::{
    ffi::{c_int, c_void},
    io,
    ptr::null_mut,
};
use tikv_jemalloc_sys as jemalloc;

pub(super) fn install() -> io::Result<()> {
    let methods = ffi::sqlite3_mem_methods {
        xMalloc: Some(malloc),
        xFree: Some(free),
        xRealloc: Some(realloc),
        xSize: Some(size),
        xRoundup: Some(roundup),
        xInit: Some(init),
        xShutdown: Some(shutdown),
        pAppData: null_mut(),
    };
    // SAFETY: SQLite copies the methods during the call, and they keep to its
    // contract (below). The second call takes one int.
    let answers = unsafe {
        [
            ffi::sqlite3_config(ffi::SQLITE_CONFIG_MALLOC, &raw const methods),
            // Nobody reads SQLite's own count of its memory, and it costs a lock
            // that all threads share on each request.
            ffi::sqlite3_config(ffi::SQLITE_CONFIG_MEMSTATUS, c_int::from(false)),
        ]
    };
    if answers == [ffi::SQLITE_OK; 2] {
        return Ok(());
    }
    Err(io::Error::other(format!(
        "SQLite did not take the allocator of this program: it was in use before (answers {answers:?})"
    )))
}

// SAFETY, all below: SQLite gives back only what it got here, once. Null is its
// sign for "no memory", and it turns that into SQLITE_NOMEM.
unsafe extern "C" fn malloc(n: c_int) -> *mut c_void {
    match usize::try_from(n) {
        Ok(n) if n > 0 => unsafe { jemalloc::malloc(n) },
        _ => null_mut(),
    }
}
unsafe extern "C" fn free(p: *mut c_void) {
    unsafe { jemalloc::free(p) }
}
unsafe extern "C" fn realloc(p: *mut c_void, n: c_int) -> *mut c_void {
    match usize::try_from(n) {
        Ok(n) if n > 0 => unsafe { jemalloc::realloc(p, n) },
        // jemalloc would free `p`. SQLite keeps it after a null.
        _ => null_mut(),
    }
}
/// All of it is usable, and it is never less than what was asked for.
unsafe extern "C" fn size(p: *mut c_void) -> c_int {
    let n = unsafe { jemalloc::malloc_usable_size(p) };
    c_int::try_from(n).unwrap_or(c_int::MAX)
}
unsafe extern "C" fn roundup(n: c_int) -> c_int {
    n.saturating_add(7) & !7
}
unsafe extern "C" fn init(_: *mut c_void) -> c_int {
    ffi::SQLITE_OK
}
unsafe extern "C" fn shutdown(_: *mut c_void) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::cast_sign_loss)]
    fn the_methods_keep_to_the_contract_of_sqlite() {
        unsafe {
            for none in [0, -1, c_int::MIN] {
                assert!(malloc(none).is_null());
            }
            for n in (1..300).chain([4096, 4368, 65_536, 131_072, 10_000_000]) {
                let p = malloc(n);
                assert!(!p.is_null() && p.addr().is_multiple_of(8), "{n}");
                assert!(
                    size(p) >= n && roundup(n) >= n && roundup(n) % 8 == 0,
                    "{n}"
                );
                assert!(roundup(n) < n + 8);
                // Every byte that `size` names may be used.
                p.cast::<u8>().write_bytes(0xa5, size(p) as usize);
                let more = realloc(p, 2 * n);
                assert!(!more.is_null() && more.addr().is_multiple_of(8) && size(more) >= 2 * n);
                let kept = std::slice::from_raw_parts(more.cast::<u8>(), n as usize);
                assert!(kept.iter().all(|b| *b == 0xa5), "{n}");
                // A refused one leaves the old memory as it was.
                assert!(realloc(more, 0).is_null() && realloc(more, -5).is_null());
                assert!(kept.iter().all(|b| *b == 0xa5), "{n}");
                free(more);
            }
            free(null_mut());
            assert_eq!(roundup(c_int::MAX) % 8, 0);
            let most = malloc(c_int::MAX);
            assert!(most.is_null() || size(most) == c_int::MAX);
            free(most);
        }
    }
}
