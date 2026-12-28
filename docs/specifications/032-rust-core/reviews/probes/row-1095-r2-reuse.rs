//! Deterministic fd-number reuse during the candidate's actual ProcSource reads.
//! Inject as a child of tests/native/worktrees.rs in an isolated checkout.
use super::*;
use std::io::Write;

#[test]
fn review_reused_descriptor_must_not_name_an_unheld_worktree() {
    let clone = Clone::new("review-reused-fd");
    clone.serve("app", 12, 0);
    let unheld = clone.worktree("trees/refused", 5, 0);
    let other = clone.worktree("trees/held", 7, 0);
    clone.lock(&other, "POSIX");
    let info = clone.open(&unheld);
    let fd = clone.base().join(format!("proc/1/fd/{}", clone.fds.get()));
    let key = clone.source.file_key(&other).unwrap();
    fs::remove_file(&info).unwrap();
    assert!(std::process::Command::new("mkfifo").arg(&info).status().unwrap().success());
    let restored = unheld.clone();
    let changed = other.clone();
    let writer = std::thread::spawn(move || {
        // Opening the writer completes only after ProcSource has read the
        // initial symlink and opened fdinfo for reading. Its copied fdinfo
        // belongs to B; by the last symlink read this fd number names A again.
        let mut out = fs::OpenOptions::new().write(true).open(&info).unwrap();
        fs::remove_file(&fd).unwrap();
        symlink(&changed, &fd).unwrap();
        writeln!(out, "pos:\t0\nlock:\t1: POSIX ADVISORY WRITE 1 {key} 0 EOF").unwrap();
        fs::remove_file(&fd).unwrap();
        symlink(&restored, &fd).unwrap();
        // read_to_end cannot complete until this writer closes, so the final
        // readlink is guaranteed to see A, not B. A was never held.
    });
    let row = clone.json();
    writer.join().unwrap();
    let root = clone.base().join("trees/refused");
    println!("REUSE first=A(unheld), fdinfo=B(held,key={}), last=A(unheld); compared={:?}",
        clone.source.file_key(&other).unwrap(), row);
    assert!(!row["worktrees"].as_array().into_iter().flatten().any(|w|
        w["root"].as_str() == root.to_str()),
        "the lock of B was attributed to A, which was never held: {row:?}");
}
