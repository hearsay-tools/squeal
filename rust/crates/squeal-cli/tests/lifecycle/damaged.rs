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

/// Stable writes this under locks/store-recovery.sqlite. A mark with
/// another inode belongs to a previous file at the same path.
fn mark(r: &Repo, current: bool) {
    use std::os::unix::fs::MetadataExt;
    let file = fs::metadata(r.dir.join("store.sqlite")).unwrap();
    let ino = file.ino() + u64::from(!current);
    let text = format!(
        r#"{{"at":1,"problem":"damaged index","found":"full-check","file":{{"dev":{},"ino":{ino}}}}}"#,
        file.dev()
    );
    fs::write(r.dir.join("store.sqlite.check-failed"), text).unwrap();
}

fn made() -> Repo {
    let r = Repo::new();
    fs::create_dir(&r.dir).unwrap();
    let db = r.db();
    db.execute_batch("PRAGMA auto_vacuum=incremental; PRAGMA journal_mode=WAL; BEGIN")
        .unwrap();
    let sql = include_str!("../../../../../test/contracts/store/schema.sql");
    db.execute_batch(sql.split("-- database: code.sqlite").next().unwrap())
        .unwrap();
    db.execute_batch("INSERT INTO meta VALUES ('kept','yes'); COMMIT")
        .unwrap();
    r
}

fn zero_page(r: &Repo, name: &str) {
    use std::os::unix::fs::FileExt;
    let page: u32 = r
        .db()
        .query_row(
            "SELECT rootpage FROM sqlite_schema WHERE name=?",
            [name],
            |row| row.get(0),
        )
        .unwrap();
    let file = fs::OpenOptions::new()
        .write(true)
        .open(r.dir.join("store.sqlite"))
        .unwrap();
    file.write_all_at(&[0; 4096], u64::from(page - 1) * 4096)
        .unwrap();
}

#[test]
fn a_zeroed_meta_page_is_a_failed_open_without_a_full_check() {
    let r = made();
    zero_page(&r, "meta");
    r.run(&["start"], 0);
    assert!(
        r.db()
            .prepare("SELECT 1 FROM meta WHERE key='store.recovered'")
            .unwrap()
            .exists([])
            .unwrap()
    );
}

#[test]
fn a_stable_full_check_mark_recovers_a_damaged_index_but_not_while_an_idle_reader_owns_the_wal() {
    let r = made();
    zero_page(&r, "test_file_keys_by_key");
    mark(&r, true);
    let reader = r.db();
    reader.execute_batch("SELECT 1 FROM meta").unwrap();
    let out = r.run(&["start"], 1);
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("lock"),
        "{out:?}"
    );
    assert!(r.dir.join("store.sqlite.check-failed").is_file());
    drop(reader);
    r.run(&["start"], 0);
    assert!(!r.dir.join("store.sqlite.check-failed").exists());
    let text = String::from_utf8(r.run(&["status", "--notes"], 0).stdout).unwrap();
    assert!(text.contains("full integrity check"), "{text}");
}

#[test]
fn a_missing_wal_and_a_mark_for_a_previous_file_are_not_damage() {
    let r = made();
    assert!(!r.dir.join("store.sqlite-wal").exists());
    mark(&r, false);
    r.run(&["start"], 0);
    assert!(
        r.db()
            .prepare("SELECT 1 FROM meta WHERE key='kept'")
            .unwrap()
            .exists([])
            .unwrap()
    );
}

fn await_check(ready: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(8);
    while !ready() {
        assert!(Instant::now() < end, "no answer from the daily check");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_daily_check_marks_a_bad_index_and_stops_before_the_next_start_recovers_it() {
    let r = made();
    zero_page(&r, "test_file_keys_by_key");
    r.run(&["start"], 0);
    let mark = r.dir.join("store.sqlite.check-failed");
    await_check(|| mark.exists());
    assert!(fs::read_to_string(&mark).unwrap().contains("full-check"));
    let lock = fs::File::open(r.layout().unwrap().lifetime_lock().unwrap()).unwrap();
    await_check(|| lock.try_lock().is_ok());
    drop(lock);
    r.run(&["start"], 0);
    assert!(!mark.exists());
    let text = String::from_utf8(r.run(&["status", "--notes"], 0).stdout).unwrap();
    assert!(text.contains("full integrity check"), "{text}");
}

#[test]
fn a_healthy_check_leaves_a_day_claim_but_no_holder() {
    let r = made();
    r.run(&["start"], 0);
    await_check(|| {
        let settled = "SELECT count(*) FROM meta WHERE key='store.full-check'
            AND NOT EXISTS(SELECT 1 FROM meta WHERE key='store.full-check.holder')";
        r.db()
            .query_row(settled, [], |row| row.get::<_, i64>(0))
            .unwrap()
            == 1
    });
}

#[test]
fn a_hook_after_recovery_registers_and_runs_the_edit_between_hooks() {
    let r = Repo::new();
    fs::create_dir(&r.dir).unwrap();
    fs::write(r.dir.join("store.sqlite"), [42; 500]).unwrap();
    let config = r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#;
    fs::write(r.root.join("squeal.config.json"), config).unwrap();
    let file = r.root.join("x.test.mjs");
    fs::write(&file, "import t from 'node:test'; t('before', () => {});").unwrap();
    let first = stable_alive::session_start(&r);
    assert!(
        first.contains("squeal start") && !first.contains("delete"),
        "{first}"
    );
    fs::write(
        file,
        "import t from 'node:test'; t('after', () => { throw Error('between hooks'); });",
    )
    .unwrap();
    let second = stable_alive::session_start(&r);
    assert!(second.contains("registered at revision"), "{second}");
    // Do not request the run with status --wait: the new engine must find it.
    let end = Instant::now() + Duration::from_secs(30);
    let db = r.db();
    while !db
        .prepare("SELECT 1 FROM results WHERE outcome='fail'")
        .unwrap()
        .exists([])
        .unwrap()
    {
        assert!(Instant::now() < end, "edited test never failed");
        std::thread::sleep(Duration::from_millis(50));
    }
    let why = r.run(&["status"], 0);
    let text = String::from_utf8_lossy(&why.stdout);
    assert!(text.contains("after"), "{text}");
}

#[test]
fn a_refused_secondary_lock_leaves_every_damaged_store_in_place() {
    use std::os::unix::fs::PermissionsExt;
    if squeal_presence::host::uid() == 0 {
        return;
    }
    let r = damaged();
    let lint = r.dir.join("lint.sqlite");
    fs::set_permissions(&lint, fs::Permissions::from_mode(0o400)).unwrap();
    r.run(&["start"], 1);
    for name in ["store", "code", "lint"] {
        let file = r.dir.join(format!("{name}.sqlite"));
        assert_eq!(fs::metadata(&file).unwrap().len(), 500, "{name}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_failed_rebuild_does_not_make_an_archive() {
    let r = damaged();
    // Limit only the child's files. The schema alone needs more than 128 KiB.
    let out = r
        .cmd("sh")
        .args([
            "-c",
            "ulimit -f 128 || exit 2; trap '' XFSZ; exec \"$0\" start",
            env!("CARGO_BIN_EXE_squeal"),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("could not recover"),
        "{out:?}"
    );
    for suffix in ["", "-wal", "-shm"] {
        assert_eq!(
            fs::read(r.dir.join(format!("store.sqlite{suffix}"))).unwrap(),
            [42; 500]
        );
    }
    for entry in fs::read_dir(&r.dir).unwrap() {
        let name = entry.unwrap().file_name();
        assert!(!name.to_string_lossy().contains(".corrupt-"), "{name:?}");
    }
    r.run(&["start"], 0);
}

#[test]
fn a_broken_registration_index_is_marked_even_when_the_daily_check_is_not_due() {
    use std::os::unix::fs::FileExt;
    let r = made();
    let config = r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#;
    fs::write(r.root.join("squeal.config.json"), config).unwrap();
    fs::write(
        r.root.join("x.test.mjs"),
        "import t from 'node:test';t('real',()=>{});",
    )
    .unwrap();
    r.run(&["start"], 0);
    r.run(&["status", "x.test.mjs", "--wait=15000"], 0);
    r.run(&["stop"], 0);
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis()
        .to_string();
    r.db()
        .execute(
            "INSERT OR REPLACE INTO meta VALUES ('store.full-check',?)",
            [at],
        )
        .unwrap();
    let page: u32 = r
        .db()
        .query_row(
            "SELECT rootpage FROM sqlite_master WHERE name='sqlite_autoindex_test_file_keys_1'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let path = r.dir.join("store.sqlite");
    let bytes = std::array::from_fn::<_, 4096, _>(|i| (i * 37 + 19) as u8);
    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .write_all_at(&bytes, 4096 * u64::from(page - 1))
        .unwrap();
    let first = r.cli().arg("start").output().unwrap();
    let mark = r.dir.join("store.sqlite.check-failed");
    assert!(mark.exists(), "page {page}, {first:?}");
    assert!(fs::read_to_string(&mark).unwrap().contains("daemon"));
    let lock = fs::File::open(r.layout().unwrap().lifetime_lock().unwrap()).unwrap();
    await_check(|| lock.try_lock().is_ok());
    drop(lock);
    r.run(&["start"], 0);
    r.run(&["status", "x.test.mjs", "--wait=15000"], 0);
    assert!(!mark.exists());
    let saved: Vec<_> = fs::read_dir(&r.dir)
        .unwrap()
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("store.sqlite.corrupt-")
                && e.metadata().unwrap().len() >= 4096 * u64::from(page)
        })
        .collect();
    assert_eq!(saved.len(), 1);
    let mut found = [0; 4096];
    fs::File::open(saved[0].path())
        .unwrap()
        .read_exact_at(&mut found, 4096 * u64::from(page - 1))
        .unwrap();
    assert_eq!(found, bytes);
}
