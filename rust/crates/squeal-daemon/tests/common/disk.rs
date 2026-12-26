//! SQLite's file calls of a whole process, written down, for tests of what a
//! kill or a loss of power leaves. Only for a child process of its own: it
//! becomes the default of every connection there.
#![allow(unsafe_code)]
use rusqlite::ffi::{self, sqlite3_file, sqlite3_int64, sqlite3_io_methods, sqlite3_vfs};
use std::{
    collections::HashMap,
    ffi::{CStr, c_char, c_int, c_void},
    path::Path,
    ptr,
    sync::{Mutex, OnceLock},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Write(usize, Vec<u8>),
    Cut(usize),
    Sync,
    Delete,
}

struct Disk {
    /// The file's name without its folder, and what was done to it.
    acts: Vec<(String, Act)>,
    /// How many of them are not syncs.
    writes: usize,
    kill: Option<usize>,
    names: HashMap<usize, String>,
}

static DISK: Mutex<Option<Disk>> = Mutex::new(None);
static UNIX: OnceLock<Unix> = OnceLock::new();

/// SQLite's own layer. Only its functions are used.
struct Unix(sqlite3_vfs, sqlite3_io_methods);
// SAFETY: function addresses, never written again.
unsafe impl Send for Unix {}
unsafe impl Sync for Unix {}

/// From here on, and for good. The process dies instead of the write, cut or
/// deletion with the number `kill`.
pub fn watch(kill: Option<usize>) {
    *DISK.lock().unwrap() = Some(Disk {
        acts: vec![],
        writes: 0,
        kill,
        names: HashMap::new(),
    });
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

/// All since the last call.
pub fn acts() -> Vec<(String, Act)> {
    std::mem::take(&mut DISK.lock().unwrap().as_mut().unwrap().acts)
}

impl Disk {
    fn add(&mut self, name: String, act: Act) {
        if act != Act::Sync {
            if self.kill == Some(self.writes) {
                // SAFETY: the end of this very process.
                unsafe { libc::kill(libc::getpid(), libc::SIGKILL) };
                loop {
                    std::thread::park();
                }
            }
            self.writes += 1;
        }
        self.acts.push((name, act));
    }
}

fn done(file: *mut sqlite3_file, act: Act) {
    let mut disk = DISK.lock().unwrap();
    let disk = disk.as_mut().unwrap();
    disk.add(disk.names[&file.addr()].clone(), act);
}

fn name(path: *const c_char) -> String {
    if path.is_null() {
        return String::new();
    }
    // SAFETY: a path of SQLite, which ends in a zero.
    let path = unsafe { CStr::from_ptr(path) }.to_str().unwrap();
    let name = Path::new(path).file_name().unwrap();
    name.to_str().unwrap().to_owned()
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
        let opened = unix().0.xOpen.unwrap()(vfs, path, file, flags, out);
        if opened == ffi::SQLITE_OK {
            let mut disk = DISK.lock().unwrap();
            let names = &mut disk.as_mut().unwrap().names;
            names.insert(file.addr(), name(path));
            // A journal has another table than a store: no locks. All of them
            // write, cut and sync with the same functions.
            (*file).pMethods = Box::leak(Box::new(sqlite3_io_methods {
                xWrite: Some(write),
                xTruncate: Some(truncate),
                xSync: Some(sync),
                ..*(*file).pMethods
            }));
        }
        opened
    }
}

unsafe extern "C" fn delete(vfs: *mut sqlite3_vfs, path: *const c_char, dir: c_int) -> c_int {
    let mut disk = DISK.lock().unwrap();
    disk.as_mut().unwrap().add(name(path), Act::Delete);
    drop(disk);
    unsafe { unix().0.xDelete.unwrap()(vfs, path, dir) }
}

unsafe extern "C" fn write(
    file: *mut sqlite3_file,
    from: *const c_void,
    len: c_int,
    at: sqlite3_int64,
) -> c_int {
    // SAFETY: `len` bytes to write.
    let bytes = unsafe { std::slice::from_raw_parts(from.cast::<u8>(), len as usize) };
    done(file, Act::Write(at as usize, bytes.to_vec()));
    unsafe { unix().1.xWrite.unwrap()(file, from, len, at) }
}

unsafe extern "C" fn truncate(file: *mut sqlite3_file, len: sqlite3_int64) -> c_int {
    done(file, Act::Cut(len as usize));
    unsafe { unix().1.xTruncate.unwrap()(file, len) }
}

unsafe extern "C" fn sync(file: *mut sqlite3_file, flags: c_int) -> c_int {
    done(file, Act::Sync);
    unsafe { unix().1.xSync.unwrap()(file, flags) }
}
