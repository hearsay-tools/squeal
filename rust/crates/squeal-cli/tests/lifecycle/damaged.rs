//! 032-1124: a failed open is not a permanent ban on validation.
use super::*;

fn damaged() -> Repo {
    let r = Repo::new();
    fs::create_dir(&r.dir).unwrap();
    for name in ["store", "code", "lint"] {
        for suffix in ["", "-wal", "-shm"] {
            fs::write(r.dir.join(format!("{name}.sqlite{suffix}")), [42; 500]).unwrap();
        }
    }
    r
}

#[test]
fn a_start_preserves_the_damaged_stores_and_their_sidecars() {
    let r = damaged();
    r.run(&["start"], 0);
    for name in ["store", "code", "lint"] {
        let prefix = format!("{name}.sqlite.corrupt-");
        let mut saves = fs::read_dir(&r.dir)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().into_string().unwrap())
            .filter(|file| {
                file.starts_with(&prefix) && !file.ends_with("-wal") && !file.ends_with("-shm")
            });
        let save = saves.next().unwrap();
        assert!(saves.next().is_none());
        for suffix in ["", "-wal", "-shm"] {
            assert_eq!(
                fs::read(r.dir.join(format!("{save}{suffix}"))).unwrap(),
                [42; 500]
            );
        }
    }
    let text = String::from_utf8(r.run(&["status", "--notes"], 0).stdout).unwrap();
    assert_eq!(text.matches("the baseline was lost").count(), 1, "{text}");
    r.run(&["stop"], 0);
}

#[test]
fn a_stable_owner_or_another_recovery_keeps_the_files_in_place() {
    for id in ["1234567890abcdef", "store-recovery"] {
        let r = damaged();
        fs::create_dir(r.dir.join("locks")).unwrap();
        let guard = Connection::open(r.dir.join(format!("locks/{id}.sqlite"))).unwrap();
        guard.execute_batch("BEGIN EXCLUSIVE").unwrap();
        let out = r.run(&["start"], 1);
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("lock"),
            "{out:?}"
        );
        for name in ["store", "code", "lint"] {
            assert_eq!(
                fs::read(r.dir.join(format!("{name}.sqlite"))).unwrap(),
                [42; 500]
            );
        }
        drop(guard);
        r.run(&["start"], 0);
    }
}

#[test]
fn a_damaged_store_on_read_only_storage_is_not_moved() {
    use std::os::unix::fs::PermissionsExt;
    if squeal_presence::host::uid() == 0 {
        return;
    }
    let r = damaged();
    let path = r.dir.join("store.sqlite");
    for (p, mode) in [(&path, 0o400), (&r.dir, 0o500)] {
        let previous = fs::metadata(p).unwrap().permissions();
        fs::set_permissions(p, fs::Permissions::from_mode(mode)).unwrap();
        let result = r.cli().arg("start").output().unwrap();
        fs::set_permissions(p, previous).unwrap();
        assert!(!result.status.success());
        assert_eq!(fs::read(&path).unwrap(), [42; 500]);
    }
}

#[test]
fn a_newer_store_is_not_recovered_even_when_sqlite_says_notadb() {
    let r = Repo::new();
    fs::create_dir(&r.dir).unwrap();
    let path = r.dir.join("store.sqlite");
    r.db().execute_batch("PRAGMA user_version=2").unwrap();
    let mut before = fs::read(&path).unwrap();
    for format in [1, 3] {
        before[19] = format;
        fs::write(&path, &before).unwrap();
        r.run(&["start"], 1);
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}

#[test]
fn two_starts_preserve_one_copy_of_a_truncated_store() {
    let r = Repo::new();
    fs::create_dir(&r.dir).unwrap();
    let path = r.dir.join("store.sqlite");
    r.db()
        .execute_batch("CREATE TABLE t(i); PRAGMA user_version=1")
        .unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .set_len(4096)
        .unwrap();
    let before = fs::read(&path).unwrap();
    let spawn = || {
        r.cli()
            .arg("start")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let outputs = [spawn(), spawn()].map(|c| c.wait_with_output().unwrap());
    assert!(outputs.iter().any(|o| o.status.success()), "{outputs:?}");
    let saved: Vec<_> = fs::read_dir(&r.dir)
        .unwrap()
        .flatten()
        .filter(|f| {
            f.file_name()
                .to_string_lossy()
                .starts_with("store.sqlite.corrupt-")
        })
        .collect();
    assert_eq!(saved.len(), 1);
    assert_eq!(fs::read(saved[0].path()).unwrap(), before);
}
