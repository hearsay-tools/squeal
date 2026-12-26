//! 032-703: a kill during the first start left stores with their first page only.
//! `squeal start` completes them, as a hook does.
use super::{
    unreachable::{Bed, test},
    *,
};
use std::os::unix::fs::PermissionsExt;

/// The stores of a stopped daemon, gone but for the first pages of `half`.
fn cut_off(bed: &Bed, half: &[&str], also: &str) {
    assert!(bed.cli().arg("stop").status().unwrap().success());
    let dir = bed.r.root.join(".git/squeal");
    for name in ["store", "code", "lint"] {
        for suffix in ["", "-wal", "-shm"] {
            let _ = fs::remove_file(dir.join(format!("{name}.sqlite{suffix}")));
        }
        let path = dir.join(format!("{name}.sqlite"));
        fs::write(&path, "").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        if half.contains(&name) {
            let sql = "PRAGMA auto_vacuum=INCREMENTAL; PRAGMA journal_mode=WAL;";
            let db = Connection::open(&path).unwrap();
            db.execute_batch(&format!("{sql} {also}")).unwrap();
        }
    }
}

#[test]
fn starts_over_stores_that_were_cut_off() {
    for half in [&["store"][..], &["store", "code", "lint"]] {
        let bed = Bed::of(&test(0), true, "022");
        cut_off(&bed, half, "");
        bed.starts();
        bed.passes();
    }
}

#[test]
fn a_store_with_a_table_and_no_version_is_refused_and_kept() {
    let bed = Bed::of(&test(0), true, "022");
    cut_off(&bed, &["store"], "CREATE TABLE notes(text)");
    let store = bed.r.root.join(".git/squeal/store.sqlite");
    let before = fs::read(&store).unwrap();
    let out = bed.cli().arg("start").output().unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    let want = "unsupported store version 0";
    assert!(!out.status.success() && said.contains(want), "{out:?}");
    assert_eq!(fs::read(&store).unwrap(), before);
}
