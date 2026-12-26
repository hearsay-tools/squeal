//! SQLite's file calls of a whole process, counted, for tests of what a kill
//! leaves. Only for a child process of its own: it becomes the default of every
//! connection there.
#![allow(unsafe_code)]
use rusqlite::ffi::{self, sqlite3_file, sqlite3_int64, sqlite3_io_methods, sqlite3_vfs};
use std::{
    ffi::{c_char, c_int, c_void},
    ptr,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
};

static WRITES: AtomicUsize = AtomicUsize::new(0);
static KILL: AtomicUsize = AtomicUsize::new(usize::MAX);
static UNIX: OnceLock<Unix> = OnceLock::new();

/// SQLite's own layer. Only its functions are used.
struct Unix(sqlite3_vfs, sqlite3_io_methods);
// SAFETY: function addresses, never written again.
unsafe impl Send for Unix {}
unsafe impl Sync for Unix {}

/// From here on, and for good. The process dies instead of the write, cut or
/// deletion with the number `kill`.
pub fn watch(kill: Option<usize>) {
    KILL.store(kill.unwrap_or(usize::MAX), SeqCst);
    // SAFETY: SQLite's own system layer, copied with calls of ours in front. The
    // copies are leaked, since SQLite keeps their addresses.
    unsafe {
        let mut db = ptr::null_mut();
        let mut file: *mut sqlite3_file = ptr::null_mut();
        let dir = tempfile::tempdir().unwrap();
        let path = std::ffi::CString::new(dir.path().join("x").to_str().unwrap()).unwrap();
        assert_eq!(ffi::sqlite3_open(path.as_ptr(), &mut db), ffi::SQLITE_OK);
        let file_of = ffi::SQLITE_FCNTL_FILE_POINTER;
        ffi::sqlite3_file_control(db, c"main".as_ptr(), file_of, (&raw mut file).cast());
        let methods = *(*file).pMethods;
        ffi::sqlite3_close(db);
        let unix = ffi::sqlite3_vfs_find(ptr::null());
        assert!(UNIX.set(Unix(*unix, methods)).is_ok(), "watched twice");
        let ours = Box::leak(Box::new(sqlite3_vfs {
            pNext: ptr::null_mut(),
            zName: c"counted".as_ptr(),
            xOpen: Some(open),
            xDelete: Some(delete),
            ..*unix
        }));
        assert_eq!(ffi::sqlite3_vfs_register(ours, 1), ffi::SQLITE_OK);
    }
}

fn unix() -> &'static Unix {
    UNIX.get().unwrap()
}

fn step() {
    if WRITES.fetch_add(1, SeqCst) == KILL.load(SeqCst) {
        // SAFETY: the end of this very process.
        unsafe { libc::kill(libc::getpid(), libc::SIGKILL) };
        loop {
            std::thread::park();
        }
    }
}

// SAFETY of all below: SQLite calls them with what it gives its own layer, and
// each hands exactly that on.
unsafe extern "C" fn open(
    vfs: *mut sqlite3_vfs,
    path: ffi::sqlite3_filename,
    file: *mut sqlite3_file,
    flags: c_int,
    out: *mut c_int,
) -> c_int {
    unsafe {
        let done = unix().0.xOpen.unwrap()(vfs, path, file, flags, out);
        if done == ffi::SQLITE_OK {
            // A journal has another table than a store: no locks. All of them
            // write and cut with the same functions.
            (*file).pMethods = Box::leak(Box::new(sqlite3_io_methods {
                xWrite: Some(write),
                xTruncate: Some(truncate),
                ..*(*file).pMethods
            }));
        }
        done
    }
}

unsafe extern "C" fn delete(vfs: *mut sqlite3_vfs, path: *const c_char, dir: c_int) -> c_int {
    step();
    unsafe { unix().0.xDelete.unwrap()(vfs, path, dir) }
}

unsafe extern "C" fn write(
    file: *mut sqlite3_file,
    from: *const c_void,
    len: c_int,
    at: sqlite3_int64,
) -> c_int {
    step();
    unsafe { unix().1.xWrite.unwrap()(file, from, len, at) }
}

unsafe extern "C" fn truncate(file: *mut sqlite3_file, len: sqlite3_int64) -> c_int {
    step();
    unsafe { unix().1.xTruncate.unwrap()(file, len) }
}
