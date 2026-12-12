//! The host probes on live states (row 032-16): real child processes alive, exited and reaped,
//! and exited and not reaped; permit locks held by another process; unreadable permits; the slot
//! directory from the environment and the user config.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use rusqlite::Connection;
use squeal_json::Value;
use squeal_presence::host::{
    HarnessProcess, HeldPermit, HostEnv, HostProbes, Probes, ProcRoot, RepositoryId, SlotDir,
    held_permits, pid_namespace, read_proc_stat, read_record, repository_id, slow_slot_dir_of,
};

/// A private directory (mode 0700) under the system's temporary directory, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "squeal-host-{label}-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        Self(fs::canonicalize(&path).unwrap())
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700));
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn proc_root_reads_the_fixture_namespace_and_load_file() {
    let tmp = TempDir::new("proc");
    let root = ProcRoot::new(&tmp.0);
    fs::create_dir_all(tmp.0.join("proc/self/ns")).unwrap();
    std::os::unix::fs::symlink("pid:[fixture]", tmp.0.join("proc/self/ns/pid")).unwrap();
    fs::write(tmp.0.join("proc/loadavg"), "1.25 2.50 3.75 1/100 42\n").unwrap();
    assert_eq!(root.pid_namespace().as_deref(), Some("pid:[fixture]"));
    assert_eq!(root.bytes("loadavg").unwrap(), b"1.25 2.50 3.75 1/100 42\n");
}

/// This process's uid: the owner of a directory it makes.
fn uid() -> u32 {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(&TempDir::new("uid").0).unwrap().uid()
}

/// The SQL `takePermit` runs under its exclusive lock, with the holder `pid`, `wt`, `since`.
fn holder_sql(pid: i64, wt: &str, since: i64) -> String {
    format!(
        "CREATE TABLE IF NOT EXISTS holder (pid INTEGER NOT NULL, worktree_id TEXT NOT NULL, since INTEGER NOT NULL);
         DELETE FROM holder; INSERT INTO holder VALUES ({pid}, '{wt}', {since});"
    )
}

/// Writes `sql` into the database `path`, unlocked.
fn write_db(path: &Path, sql: &str) {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(sql).unwrap();
}

/// Another process holding the permit `path` as `takePermit` does (`locking_mode = EXCLUSIVE`,
/// `BEGIN EXCLUSIVE`, `sql`, `COMMIT`) until it is dropped.
struct Holder(Child);

impl Holder {
    fn start(path: &Path, sql: &str) -> Self {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "hold_a_permit", "--ignored", "--nocapture"])
            .env("SQUEAL_HOLD_PERMIT", path)
            .env("SQUEAL_HOLD_SQL", sql)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap()).lines();
        for line in out.by_ref() {
            if line.unwrap() == "held" {
                // Drain what the test harness prints after, so it never writes to a closed pipe.
                std::thread::spawn(move || out.for_each(drop));
                return Holder(child);
            }
        }
        let _ = child.wait();
        panic!("the holder exited before it held {}", path.display());
    }
}

impl Drop for Holder {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let _ = self.0.wait();
    }
}

/// Run in a child process by [`Holder`]: holds the permit until stdin closes.
#[test]
#[ignore = "a helper process, started by the tests that need a permit held"]
fn hold_a_permit() {
    let (Ok(path), Ok(sql)) = (
        std::env::var("SQUEAL_HOLD_PERMIT"),
        std::env::var("SQUEAL_HOLD_SQL"),
    ) else {
        return;
    };
    let conn = Connection::open(path).unwrap();
    conn.busy_timeout(Duration::ZERO).unwrap();
    conn.query_row("PRAGMA locking_mode = EXCLUSIVE", [], |_| Ok(()))
        .unwrap();
    conn.execute_batch(&format!("BEGIN EXCLUSIVE; {sql} COMMIT;"))
        .unwrap();
    println!("held");
    std::io::stdout().flush().unwrap();
    let mut rest = String::new();
    let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut rest);
    drop(conn);
}

/// The names and sizes of the files in `dir`, sorted.
fn listing(dir: &Path) -> Vec<(String, u64)> {
    let mut names: Vec<(String, u64)> = fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (
                e.file_name().to_string_lossy().into_owned(),
                e.metadata().unwrap().len(),
            )
        })
        .collect();
    names.sort();
    names
}

fn record(held: &[HeldPermit]) -> Vec<(String, bool)> {
    held.iter()
        .map(|p| (squeal_json::to_string(&p.record), p.unknown))
        .collect()
}

#[test]
fn held_permits_reads_live_locks_and_their_records() {
    let dir = TempDir::new("permits");
    let d = dir.0.to_str().unwrap();
    let uid = uid();
    // `slow.lock` held by another process, with the files its holder runs.
    let files = r#"[{"project":"p","path":"a.test.ts","durationMs":null,"extra":1}]"#;
    let held_sql = format!(
        "{} CREATE TABLE holding (pid INTEGER NOT NULL, since INTEGER NOT NULL, files TEXT NOT NULL);
         INSERT INTO holding VALUES (4242, 1000, '{files}');",
        holder_sql(4242, "wt-a", 1000)
    );
    let _first = Holder::start(&dir.0.join("slow.lock"), &held_sql);
    // `slow.1.lock` free, with a stale holder row: not held, not listed.
    write_db(&dir.0.join("slow.1.lock"), &holder_sql(1, "wt-old", 5));
    // `slow.2.lock` held, its holding stamp an earlier holder's: no files.
    let stale = format!(
        "{} CREATE TABLE holding (pid INTEGER NOT NULL, since INTEGER NOT NULL, files TEXT NOT NULL);
         INSERT INTO holding VALUES (1, 1, '[]');",
        holder_sql(7, "wt-b", 2000)
    );
    let _third = Holder::start(&dir.0.join("slow.2.lock"), &stale);
    // `slow.3.lock` is not a database: unreadable, and whether it is held is unknown.
    fs::write(
        dir.0.join("slow.3.lock"),
        b"not a database, but long enough to be read as one",
    )
    .unwrap();
    // `slow.4.lock` held with no holder table: missing.
    let _fifth = Holder::start(&dir.0.join("slow.4.lock"), "CREATE TABLE other (a);");
    // `slow.5.lock` held with a holder whose pid is text: unreadable, but known held.
    let _sixth = Holder::start(
        &dir.0.join("slow.5.lock"),
        "CREATE TABLE holder (pid, worktree_id, since); INSERT INTO holder VALUES ('9', 'wt', 1);",
    );
    // `slow.6.lock` is missing: none.
    let before = listing(&dir.0);
    let held = held_permits(d, 7.0, "slow", uid).expect("a private directory");
    assert_eq!(
        record(&held),
        vec![
            (
                format!(
                    r#"{{"kind":"holder","pid":4242,"worktreeId":"wt-a","since":1000,"files":{files}}}"#
                ),
                false
            ),
            (
                r#"{"kind":"holder","pid":7,"worktreeId":"wt-b","since":2000}"#.into(),
                false
            ),
            (r#"{"kind":"unreadable"}"#.into(), true),
            (r#"{"kind":"missing"}"#.into(), false),
            (r#"{"kind":"unreadable"}"#.into(), false),
        ]
    );
    // Two permits read only the first two files; `NaN` reads none; 0 reads one.
    assert_eq!(held_permits(d, 2.0, "slow", uid).unwrap().len(), 1);
    assert_eq!(held_permits(d, f64::NAN, "slow", uid).unwrap().len(), 0);
    assert_eq!(held_permits(d, 0.0, "slow", uid).unwrap().len(), 1);
    // The probes made no file (the journals are the holders') and left the free permit free.
    assert_eq!(listing(&dir.0), before);
    let free = Connection::open(dir.0.join("slow.1.lock")).unwrap();
    free.busy_timeout(Duration::ZERO).unwrap();
    free.execute_batch("BEGIN EXCLUSIVE; ROLLBACK;").unwrap();
}

#[test]
fn a_released_permit_is_free_again() {
    let dir = TempDir::new("release");
    let d = dir.0.to_str().unwrap();
    let holder = Holder::start(&dir.0.join("group.lint.0.lock"), &holder_sql(3, "wt", 9));
    let held = held_permits(d, 1.0, "lint", uid()).unwrap();
    assert_eq!(record(&held).len(), 1);
    drop(holder);
    assert_eq!(held_permits(d, 1.0, "lint", uid()).unwrap(), vec![]);
}

#[test]
fn an_unreadable_permit_is_held_and_unknown() {
    let dir = TempDir::new("unreadable");
    let path = dir.0.join("slow.lock");
    write_db(&path, &holder_sql(1, "wt", 1));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    let held = held_permits(dir.0.to_str().unwrap(), 1.0, "slow", uid()).unwrap();
    if fs::read(&path).is_ok() {
        // Run as root: the mode does not keep the probe out, and the permit is free.
        assert_eq!(held, vec![]);
        return;
    }
    assert_eq!(
        record(&held),
        vec![(r#"{"kind":"unreadable"}"#.into(), true)]
    );
}

#[test]
fn held_permits_throws_where_typescript_throws() {
    let dir = TempDir::new("throws");
    let d = dir.0.to_str().unwrap();
    let uid = uid();
    // A missing directory holds none.
    let missing = dir.0.join("none");
    assert_eq!(
        held_permits(missing.to_str().unwrap(), 1.0, "slow", uid),
        Some(vec![])
    );
    // A group name that is not a word, a directory others may read, another owner: thrown.
    assert_eq!(held_permits(d, 1.0, "no/name", uid), None);
    assert_eq!(held_permits(d, 1.0, "", uid), None);
    assert_eq!(held_permits(d, 1.0, "_x", uid), None);
    assert_eq!(held_permits(d, 1.0, "a-b_1", uid), Some(vec![]));
    assert_eq!(held_permits(d, 1.0, "slow", uid + 1), None);
    fs::set_permissions(&dir.0, fs::Permissions::from_mode(0o750)).unwrap();
    assert_eq!(held_permits(d, 1.0, "slow", uid), None);
    // A link to a private directory is not one (`lstat`).
    fs::set_permissions(&dir.0, fs::Permissions::from_mode(0o700)).unwrap();
    let inner = dir.0.join("inner");
    fs::create_dir(&inner).unwrap();
    fs::set_permissions(&inner, fs::Permissions::from_mode(0o700)).unwrap();
    let link = dir.0.join("link");
    std::os::unix::fs::symlink(&inner, &link).unwrap();
    assert_eq!(held_permits(link.to_str().unwrap(), 1.0, "slow", uid), None);
}

#[test]
fn read_record_reads_the_row_as_node_does() {
    let dir = TempDir::new("records");
    let at = |name: &str, sql: &str| {
        let path = dir.0.join(name);
        write_db(&path, sql);
        squeal_json::to_string(&read_record(&path))
    };
    let holder = "CREATE TABLE holder (pid, worktree_id, since);";
    assert_eq!(at("empty", holder), r#"{"kind":"missing"}"#);
    assert_eq!(at("none", "CREATE TABLE x (a);"), r#"{"kind":"missing"}"#);
    let real = format!("{holder} INSERT INTO holder VALUES (5.0, 'w', 6.0);");
    assert_eq!(
        at("real", &real),
        r#"{"kind":"holder","pid":5,"worktreeId":"w","since":6}"#
    );
    let fraction = format!("{holder} INSERT INTO holder VALUES (5.5, 'w', 6);");
    assert_eq!(at("fraction", &fraction), r#"{"kind":"unreadable"}"#);
    let big = format!("{holder} INSERT INTO holder VALUES (9007199254740992, 'w', 6);");
    assert_eq!(at("big", &big), r#"{"kind":"unreadable"}"#);
    let blob = format!("{holder} INSERT INTO holder VALUES (1, x'00', 6);");
    assert_eq!(at("blob", &blob), r#"{"kind":"unreadable"}"#);
    // A holding row that does not parse, or whose entries are not slot files: no files.
    let holding = "CREATE TABLE holding (pid, since, files);";
    let row = format!("{holder} INSERT INTO holder VALUES (1, 'w', 2); {holding}");
    let no_files = r#"{"kind":"holder","pid":1,"worktreeId":"w","since":2}"#;
    for (name, files) in [
        ("bad-json", "'[x'"),
        ("not-list", "'{}'"),
        ("no-duration", r#"'[{"project":"p","path":"a"}]'"#),
        ("array-entry", "'[[]]'"),
        ("not-text", "7"),
    ] {
        let sql = format!("{row} INSERT INTO holding VALUES (1, 2, {files});");
        assert_eq!(at(name, &sql), no_files, "{name}");
    }
    let sql = format!(
        r#"{row} INSERT INTO holding VALUES (1.0, 2, '[{{"project":"p","path":"a","durationMs":3.5}}]');"#
    );
    assert_eq!(
        at("files", &sql),
        r#"{"kind":"holder","pid":1,"worktreeId":"w","since":2,"files":[{"project":"p","path":"a","durationMs":3.5}]}"#
    );
    // Review wave-2c N1: the minimum SQLite integer is past the safe range, not a panic.
    let min = format!("{holder} INSERT INTO holder VALUES (-9223372036854775808, 'wt', 2);");
    assert_eq!(at("min-pid", &min), r#"{"kind":"unreadable"}"#);
    let min_holding = format!(
        "{holder} INSERT INTO holder VALUES (1, 'wt', 2); {holding} INSERT INTO holding VALUES (-9223372036854775808, 2, '[]');"
    );
    assert_eq!(
        at("min-holding", &min_holding),
        r#"{"kind":"holder","pid":1,"worktreeId":"wt","since":2}"#
    );
    // Review wave-2c N2: text with a NUL is kept whole, as Node 26 reads it (Node 22.19 cuts it).
    let nul = format!("{holder} INSERT INTO holder VALUES (1, CAST(x'610062' AS TEXT), 2);");
    assert_eq!(
        at("nul", &nul),
        r#"{"kind":"holder","pid":1,"worktreeId":"a\u0000b","since":2}"#
    );
    // A path that needs escaping in a URI.
    assert_eq!(at("a b%3F?#.lock", holder), r#"{"kind":"missing"}"#);
}

fn harness(pid: i64, start: f64, namespace: &str) -> HarnessProcess {
    HarnessProcess {
        pid,
        record: squeal_json::object! {
            "pid" => pid, "startTime" => start, "pidNamespace" => namespace,
        },
    }
}

/// The start time `/proc` records for `pid`; 0 off Linux.
fn start_of(pid: u32) -> f64 {
    read_proc_stat(&pid.to_string())
        .ok()
        .flatten()
        .map_or(0.0, |s| s.start_time)
}

/// Waits until `pid` is a zombie (Linux) or a moment has passed (elsewhere).
fn until_exited(pid: u32) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if !cfg!(target_os = "linux") {
            std::thread::sleep(Duration::from_millis(300));
            return;
        }
        let state = read_proc_stat(&pid.to_string())
            .ok()
            .flatten()
            .map(|s| s.state);
        if state.as_deref() == Some("Z") {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("{pid} did not exit");
}

#[test]
fn processes_alive_exited_and_reaped_and_exited_unreaped() {
    let probes = HostProbes::with_env(None, HostEnv::default(), uid());
    let linux = cfg!(target_os = "linux");
    let namespace = pid_namespace();
    assert_eq!(namespace.is_some(), linux);
    let ns = namespace.unwrap_or_default();

    let mut alive = Command::new("sleep").arg("30").spawn().unwrap();
    let mut unreaped = Command::new("true").spawn().unwrap();
    let mut reaped = Command::new("true").spawn().unwrap();
    let (alive_pid, unreaped_pid, reaped_pid) = (alive.id(), unreaped.id(), reaped.id());
    let alive_start = start_of(alive_pid);
    let reaped_start = start_of(reaped_pid);
    reaped.wait().unwrap();
    until_exited(unreaped_pid);
    let unreaped_start = start_of(unreaped_pid);

    let gone = |pid: u32, start: f64| probes.harness_gone(&harness(i64::from(pid), start, &ns));
    // Alive with its own start time; with another, the pid names another process.
    assert!(!gone(alive_pid, alive_start));
    assert_eq!(gone(alive_pid, alive_start + 1.0), linux);
    // A zombie and a reaped process are gone; off Linux nothing is known to be gone.
    assert_eq!(gone(unreaped_pid, unreaped_start), linux);
    assert_eq!(gone(reaped_pid, reaped_start), linux);
    // Another pid namespace's process is not known to be gone.
    let other = harness(i64::from(reaped_pid), reaped_start, "pid:[1]");
    assert!(!probes.harness_gone(&other));
    // A fractional pid names no stat file: gone.
    let fraction = HarnessProcess {
        pid: 1,
        record: squeal_json::object! { "pid" => 1.5, "startTime" => 0, "pidNamespace" => ns.as_str() },
    };
    assert_eq!(probes.harness_gone(&fraction), linux);

    // `kill(pid, 0)` reaches the live process and the zombie, not the reaped one.
    assert!(probes.pid_runs(i64::from(alive_pid)));
    assert!(probes.pid_runs(i64::from(unreaped_pid)));
    assert!(!probes.pid_runs(i64::from(reaped_pid)));
    assert!(!probes.pid_runs(1 << 40));
    // Init runs as another user: refused, so running.
    assert!(probes.pid_runs(1));

    alive.kill().unwrap();
    alive.wait().unwrap();
    unreaped.wait().unwrap();
}

#[test]
fn the_slow_slot_directory_follows_the_environment_and_the_scope() {
    let root = TempDir::new("slot");
    let uid = uid();
    let config = root.0.join("config");
    fs::create_dir_all(config.join("squeal")).unwrap();
    let env = HostEnv {
        xdg_runtime_dir: Some(root.0.join("run").to_string_lossy().into_owned()),
        xdg_config_home: Some(config.to_string_lossy().into_owned()),
        home: None,
    };
    let scope = |text: &str| {
        fs::write(config.join("squeal/config.json"), text).unwrap();
    };
    let common = root.0.join("repo.git");
    let common_text = common.to_string_lossy().into_owned();
    let run = root.0.join("run/squeal");

    // No repository id yet: TypeScript would draw one whose directory does not exist.
    scope("{}");
    assert_eq!(
        slow_slot_dir_of(&env, uid, Some(&common_text)),
        Some(SlotDir::NoRepositoryId)
    );
    assert_eq!(slow_slot_dir_of(&env, uid, None), None);
    // The id, trimmed, keys the directory.
    fs::create_dir_all(common.join("squeal")).unwrap();
    fs::write(common.join("squeal/repository-id"), "0123abcd\n").unwrap();
    let key = &squeal_keys::digest::sha256_hex(&[b"0123abcd"])[..16];
    let repo = run.join(format!("repo.{key}"));
    assert_eq!(
        slow_slot_dir_of(&env, uid, Some(&common_text)),
        Some(SlotDir::At(repo.clone()))
    );
    // Scope `user`: the base itself, with or without a row.
    scope(r#"{"capacity":{"groupSlotScope":"user","hostSlots":"x"}}"#);
    assert_eq!(
        slow_slot_dir_of(&env, uid, None),
        Some(SlotDir::At(run.clone()))
    );
    // Anything else keeps the default.
    for text in [
        r#"{"capacity":{"groupSlotScope":"users"}}"#,
        r#"{"capacity":"user"}"#,
        r#"["user"]"#,
        "{",
        "\u{feff}{\"capacity\":{\"groupSlotScope\":\"user\"}}",
    ] {
        scope(text);
        assert_eq!(
            slow_slot_dir_of(&env, uid, Some(&common_text)),
            Some(SlotDir::At(repo.clone())),
            "{text}"
        );
    }
    // A relative XDG_RUNTIME_DIR is ignored: `/tmp/squeal-<uid>`.
    let relative = HostEnv {
        xdg_runtime_dir: Some("run".into()),
        ..env.clone()
    };
    scope(r#"{"capacity":{"groupSlotScope":"user"}}"#);
    assert_eq!(
        slow_slot_dir_of(&relative, uid, None),
        Some(SlotDir::At(PathBuf::from(format!("/tmp/squeal-{uid}"))))
    );

    // The probes read the slot's permits there.
    fs::create_dir_all(&run).unwrap();
    fs::set_permissions(&run, fs::Permissions::from_mode(0o700)).unwrap();
    let _held = Holder::start(&run.join("slow.lock"), &holder_sql(11, "wt", 12));
    let probes = HostProbes::with_env(None, env.clone(), uid);
    let held = probes.slow_slot_permits(1.0).unwrap();
    assert_eq!(held[0].record["pid"], Value::Int(11));
    // Scope `repository` without a directory for the repository: none held.
    scope("{}");
    let probes = HostProbes::with_env(Some(&common_text), env, uid);
    assert_eq!(probes.slow_slot_permits(1.0), Some(vec![]));
}

/// Whether this process ignores directory modes (root): the refusals below then do not happen.
fn modes_bind() -> bool {
    let dir = TempDir::new("modes");
    let locked = dir.0.join("locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o500)).unwrap();
    let bound = fs::write(locked.join("x"), "").is_err();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
    bound
}

#[test]
fn repository_id_answers_where_typescript_would_throw_without_writing() {
    let root = TempDir::new("repo-id");
    let common = root.0.join("repo.git");
    let squeal = common.join("squeal");
    fs::create_dir_all(&squeal).unwrap();
    // Missing: a new id would be drawn.
    assert_eq!(repository_id(&common), RepositoryId::WouldDraw);
    // A missing common dir is made by `mkdirSync`: drawn too.
    assert_eq!(
        repository_id(&root.0.join("new.git")),
        RepositoryId::WouldDraw
    );
    // Read and trimmed.
    fs::write(squeal.join("repository-id"), " 0123abcd\n").unwrap();
    assert_eq!(
        repository_id(&common),
        RepositoryId::Read("0123abcd".into())
    );
    // An id that is a directory, a dangling link, a common dir that is a file: thrown.
    let odd = root.0.join("odd.git");
    fs::create_dir_all(odd.join("squeal/repository-id")).unwrap();
    assert_eq!(repository_id(&odd), RepositoryId::Throws);
    let dangling = root.0.join("dangling.git");
    fs::create_dir_all(dangling.join("squeal")).unwrap();
    std::os::unix::fs::symlink("/nonexistent/id", dangling.join("squeal/repository-id")).unwrap();
    assert_eq!(repository_id(&dangling), RepositoryId::Throws);
    let file = root.0.join("file.git");
    fs::write(&file, "").unwrap();
    assert_eq!(repository_id(&file), RepositoryId::Throws);
    // Review wave-2c-r2 N3: a dangling link as the common dir, or as its `squeal` directory, is
    // no directory `mkdirSync` can make: thrown, not a new id.
    let linked = root.0.join("linked.git");
    std::os::unix::fs::symlink(root.0.join("missing"), &linked).unwrap();
    assert_eq!(repository_id(&linked), RepositoryId::Throws);
    let linked_squeal = root.0.join("linked-squeal.git");
    fs::create_dir(&linked_squeal).unwrap();
    std::os::unix::fs::symlink(root.0.join("missing-squeal"), linked_squeal.join("squeal"))
        .unwrap();
    assert_eq!(repository_id(&linked_squeal), RepositoryId::Throws);
    if !modes_bind() {
        return;
    }
    // Review wave-2c B1: a readable id in a directory the draft cannot be written to.
    fs::set_permissions(&squeal, fs::Permissions::from_mode(0o500)).unwrap();
    assert_eq!(repository_id(&common), RepositoryId::Throws);
    fs::set_permissions(&squeal, fs::Permissions::from_mode(0o700)).unwrap();
    // A missing id under a parent that cannot be written: `mkdirSync` throws.
    let locked = root.0.join("locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o500)).unwrap();
    assert_eq!(
        repository_id(&locked.join("repo.git")),
        RepositoryId::Throws
    );
    // An existing `squeal` directory under it is no matter: only `squeal` itself is written.
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
    fs::create_dir_all(locked.join("repo.git/squeal")).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o500)).unwrap();
    assert_eq!(
        repository_id(&locked.join("repo.git")),
        RepositoryId::WouldDraw
    );
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
}
