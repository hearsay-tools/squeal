//! A held permit survives every reader this process runs: after each, another process still
//! finds it busy. The negative control shows why the rule exists: one raw open and close of the
//! permit file drops this process's lock (POSIX `fcntl` semantics).

use std::fs;
use std::os::unix::fs::symlink;

use squeal_presence::host::pool::{mark_file, permit_file, read_marks, take_permit, write_mark};
use squeal_presence::host::{held_permits, read_record};

use crate::common::{TempDir, busy_elsewhere, holder_rows, owner, wall_ms};
use crate::mark::{full, js};

#[test]
fn in_process_readers_keep_a_held_permit() {
    let base = TempDir::new("locks-readers");
    let pool = base.pool();
    let dir = pool.path();
    let permit = pool.take(0, &owner("wt"), &wall_ms).unwrap().unwrap();
    let path = permit.path().to_path_buf();
    write_mark(dir, &full()).unwrap();

    // The holder record, through SQLite's `immutable` read.
    assert_eq!(read_record(&path)["worktreeId"], "wt");
    assert!(busy_elsewhere(&path), "after read_record");
    assert_eq!(holder_rows(&path), 1);
    assert!(busy_elsewhere(&path), "after an immutable count");

    // The slow slot's probe of the same directory (other files) and of a link to the permit.
    symlink(&path, dir.join("slow.lock")).unwrap();
    let slow = held_permits(&dir.to_string_lossy(), 1.0, "slow", crate::common::uid()).unwrap();
    assert_eq!(slow.len(), 1, "the slow probe finds the linked permit held");
    assert!(busy_elsewhere(&path), "after held_permits");

    // A second take in this process, directly and through the pool.
    assert!(
        take_permit(&path, &owner("other"), &wall_ms)
            .unwrap()
            .is_none()
    );
    let rest = pool.take_up_to(2, 2, &owner("other"), &wall_ms).unwrap();
    assert_eq!(rest.iter().map(|p| p.index()).collect::<Vec<_>>(), [1]);
    assert!(busy_elsewhere(&path), "after a conflicting take");

    // Peer reads, with a hostile mark name hard-linked to the permit.
    fs::hard_link(&path, dir.join("pool.mark.hostile")).unwrap();
    let marks = read_marks(dir, &[&js("reader")], wall_ms() as f64).unwrap();
    assert_eq!(marks.len(), 1, "only the real mark");
    assert!(busy_elsewhere(&path), "after read_marks");

    // A mark write whose fixed `.tmp` is a hard link to the permit.
    let before = fs::metadata(&path).unwrap().len();
    let mut tmp = dir.join(mark_file(&full().id)).into_os_string();
    tmp.push(".tmp");
    fs::hard_link(&path, &tmp).unwrap();
    write_mark(dir, &full()).unwrap();
    assert_eq!(fs::metadata(&path).unwrap().len(), before, "not truncated");
    assert_eq!(read_record(&path)["worktreeId"], "wt");
    assert!(busy_elsewhere(&path), "after write_mark");
    drop(permit);
    assert!(!busy_elsewhere(&path));
}

/// The rule's negative control, on Linux: a raw open and close of the permit file releases it
/// while its connection still lives.
#[cfg(target_os = "linux")]
#[test]
fn a_raw_open_and_close_of_a_held_permit_drops_the_lock() {
    let base = TempDir::new("locks-raw");
    let pool = base.pool();
    let permit = pool.take(0, &owner("wt"), &wall_ms).unwrap().unwrap();
    let path = pool.path().join(permit_file(0));
    assert!(busy_elsewhere(&path));
    drop(fs::File::open(&path).unwrap());
    assert!(
        !busy_elsewhere(&path),
        "the process's lock went with the raw descriptor"
    );
    drop(permit);
}
