//! 032-412: local exec permits read the personal settings as stable 0.1.812 does
//! (`loadUserConfig().config.capacity.hostSlots`, no project cap), and a file Rust
//! refuses to read starts no command and leaves no mark or lock (032 D16).
use super::binary;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    time::{Duration, Instant},
};

fn bundle() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/claude-code/dist/cli/squeal.mjs")
}

fn cpus() -> usize {
    squeal_presence::host::host_load().cpus.max(1) as usize
}

struct Home(tempfile::TempDir);
impl Home {
    fn new() -> Self {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
        fs::create_dir_all(dir.path().join(".config/squeal")).unwrap();
        Self(dir)
    }
    fn path(&self) -> PathBuf {
        self.0.path().canonicalize().unwrap()
    }
    fn config(&self) -> PathBuf {
        self.path().join(".config/squeal/config.json")
    }
    fn write(&self, text: &str) {
        fs::write(self.config(), text).unwrap();
    }
    fn rust(&self) -> Command {
        binary(&self.path())
    }
    /// Stable 0.1.812's CLI, as committed, on the `node` the PATH names.
    fn stable(&self) -> Command {
        let mut cmd = Command::new("node");
        cmd.current_dir(self.path())
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", self.path())
            .env("TMPDIR", self.path())
            .env("XDG_RUNTIME_DIR", self.path())
            .arg(bundle());
        cmd
    }
    fn pool(&self) -> PathBuf {
        self.path().join("squeal")
    }
    fn marks(&self) -> Vec<squeal_json::Value> {
        let Ok(dir) = fs::read_dir(self.pool()) else {
            return vec![];
        };
        dir.flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("pool.mark."))
            .filter_map(|e| fs::read_to_string(e.path()).ok())
            .filter_map(|s| squeal_json::parse(&s).ok())
            .collect()
    }
}

/// The `of N` of the start line `squeal exec` prints once it holds a permit.
fn slots(out: &Output) -> usize {
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let tail = err
        .split_once("with host permit 1 of ")
        .unwrap_or_else(|| panic!("no start line: {err}"))
        .1;
    tail.split(';').next().unwrap().parse().unwrap()
}

/// Waits at most `bound` for the child, then kills it: `None` when it did not end.
fn within(mut child: Child, bound: Duration) -> Option<Output> {
    let by = Instant::now() + bound;
    while Instant::now() < by {
        if child.try_wait().unwrap().is_some() {
            return Some(child.wait_with_output().unwrap());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

fn nested(depth: usize) -> String {
    format!(
        r#"{{"capacity":{{"hostSlots":2}},"deep":{}{}}}"#,
        "[".repeat(depth),
        "]".repeat(depth)
    )
}

#[test]
fn host_slots_match_stable_for_every_spelling() {
    let cpus = cpus();
    let default = cpus.saturating_sub(1).max(1);
    let large = format!(
        r#"{{"pad":"{}","capacity":{{"hostSlots":2}}}}"#,
        "a".repeat(1 << 21)
    );
    let cases = [
        (r#"{"capacity":{"hostSlots":2}}"#.to_owned(), 2.min(cpus)),
        (r#"{"capacity":{"hostSlots":2.0}}"#.to_owned(), 2.min(cpus)),
        (r#"{"capacity":{"hostSlots":2e0}}"#.to_owned(), 2.min(cpus)),
        (r#"{"capacity":{"hostSlots":1e300}}"#.to_owned(), cpus),
        (
            r#"{"capacity":{"hostSlots":9007199254740993}}"#.to_owned(),
            cpus,
        ),
        (r#"{"capacity":{"hostSlots":1e400}}"#.to_owned(), default),
        (r#"{"capacity":{"hostSlots":"x"}}"#.to_owned(), default),
        (r#"{"capacity":{"hostSlots":0}}"#.to_owned(), default),
        (r#"{"capacity":"#.to_owned(), default),
        // Project caps never narrow a host-only command.
        (
            r#"{"capacity":{"hostSlots":3,"projects":{"/":{"slots":1}}}}"#.to_owned(),
            3.min(cpus),
        ),
        (large, 2.min(cpus)),
        (nested(1001), 2.min(cpus)),
    ];
    for (text, want) in cases {
        let home = Home::new();
        home.write(&text);
        let label = &text[..text.len().min(60)];
        let rust = slots(&home.rust().args(["exec", "--", "true"]).output().unwrap());
        assert_eq!(rust, want, "Rust for {label}");
        let stable = slots(&home.stable().args(["exec", "--", "true"]).output().unwrap());
        assert_eq!(rust, stable, "stable for {label}");
    }
}

#[test]
fn missing_file_and_directory_keep_the_default() {
    let default = cpus().saturating_sub(1).max(1);
    let home = Home::new();
    assert_eq!(
        slots(&home.rust().args(["exec", "--", "true"]).output().unwrap()),
        default
    );
    fs::create_dir(home.config()).unwrap();
    assert_eq!(
        slots(&home.rust().args(["exec", "--", "true"]).output().unwrap()),
        default
    );
}

#[test]
fn special_settings_start_nothing_and_leave_no_mark_or_lock() {
    for kind in ["fifo", "device"] {
        let home = Home::new();
        if kind == "fifo" {
            assert!(
                Command::new("mkfifo")
                    .arg(home.config())
                    .status()
                    .unwrap()
                    .success()
            );
        } else {
            symlink("/dev/null", home.config()).unwrap();
        }
        for name in ["hold", "exec"] {
            let child = home
                .rust()
                .args([name, "--", "touch", "ran"])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let out = within(child, Duration::from_secs(10))
                .unwrap_or_else(|| panic!("{kind} {name}: still waiting on the settings"));
            assert_eq!(out.status.code(), Some(125), "{kind} {name}: {out:?}");
            let err = String::from_utf8_lossy(&out.stderr);
            // The command is named as given (argv joined), never through a shell.
            let refused = format!(
                "squeal {name}: `touch ran` did not start: personal settings file {} is ",
                home.config().display()
            );
            assert!(
                err.lines().last().unwrap().starts_with(&refused),
                "{kind} {name}: {err}"
            );
            assert!(!home.path().join("ran").exists(), "{kind} {name}");
            assert!(!home.pool().exists(), "{kind} {name}: pool touched");
        }
    }
}

/// Whether another process holds the lock file: an exclusive transaction fails at once.
fn held(lock: &Path) -> bool {
    let db = rusqlite::Connection::open(lock).unwrap();
    db.busy_timeout(Duration::ZERO).unwrap();
    db.execute_batch("BEGIN EXCLUSIVE; ROLLBACK").is_err()
}

/// A held command that ends, so its wrapper releases normally, once its flag file is gone.
/// Stable's `hold` leaves its child running when the wrapper itself gets SIGTERM, so the
/// holders here are released by their command, never by a signal. It records its pid.
const HOLD: &str = r#"echo $$ > "$0.pid"; while [ -e "$0" ]; do sleep 0.1; done"#;

fn release(flag: &Path) {
    let _ = fs::remove_file(flag);
}

/// The command's process is gone: no holder outlives the test.
fn ended(flag: &Path) -> bool {
    let pid = fs::read_to_string(flag.with_extension("pid")).unwrap();
    !Command::new("kill")
        .args(["-0", pid.trim()])
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success()
}

/// Releases and then kills what is left on the way out, so a failed assertion leaks no holder.
struct Reap(Vec<Child>, Vec<PathBuf>);
impl Drop for Reap {
    fn drop(&mut self) {
        self.1.iter().for_each(|f| release(f));
        let by = Instant::now() + Duration::from_secs(3);
        for child in &mut self.0 {
            while Instant::now() < by && child.try_wait().ok().flatten().is_none() {
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[test]
fn a_third_local_command_waits_for_a_stable_holder_to_release() {
    let cpus = cpus();
    if cpus < 4 {
        // With 3 CPUs the default is 2 too: the base would wait as well.
        eprintln!("skipped: {cpus} CPUs cannot tell 2 slots from the default");
        return;
    }
    let home = Home::new();
    // Large and valid, with a real number spelling: stable keeps 2.
    home.write(&format!(
        r#"{{"pad":"{}","capacity":{{"hostSlots":2.0}}}}"#,
        "a".repeat(1 << 21)
    ));
    let mut reap = Reap(vec![], vec![]);
    for tag in ["1", "2"] {
        let flag = home.path().join(format!("hold-{tag}"));
        fs::write(&flag, "").unwrap();
        reap.1.push(flag.clone());
        let child = home
            .stable()
            .args(["hold", "--", "sh", "-c", HOLD])
            .arg(&flag)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        reap.0.push(child);
        super::wait(|| {
            home.marks()
                .iter()
                .filter(|m| m["grant"] == 1 && m["kind"] == "exec")
                .count()
                == reap.0.len()
        });
    }
    let mut indexes: Vec<_> = home
        .marks()
        .iter()
        .map(|m| m["permitIndex"].as_i64())
        .collect();
    indexes.sort();
    assert_eq!(indexes, [Some(0), Some(1)]);
    assert!(held(&home.pool().join("pool.0.lock")) && held(&home.pool().join("pool.1.lock")));
    let third = home
        .rust()
        .args(["exec", "--", "touch", "ran"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let id = third.id();
    reap.0.push(third);
    let waiting = |m: &squeal_json::Value| m["command"] == "touch ran" && m["grant"] == 0;
    let by = Instant::now() + Duration::from_secs(12);
    while !home.marks().iter().any(waiting) {
        assert!(
            !home.path().join("ran").exists(),
            "ran past two held permits: {:?}",
            home.marks()
        );
        assert!(Instant::now() < by, "no waiter mark: {:?}", home.marks());
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_secs(2));
    assert!(
        !home.path().join("ran").exists(),
        "ran past two held permits"
    );
    assert!(!home.pool().join("pool.2.lock").exists() || !held(&home.pool().join("pool.2.lock")));
    release(&reap.1[0]);
    let third = reap.0.pop().unwrap();
    assert_eq!(third.id(), id);
    let out = within(third, Duration::from_secs(20)).expect("third never started");
    assert!(home.path().join("ran").exists(), "{out:?}");
    assert_eq!(slots(&out), 2, "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("waiting for a host permit: 2 of 2"),
        "{out:?}"
    );
    release(&reap.1[1]);
    for child in reap.0.drain(..) {
        let out = within(child, Duration::from_secs(10)).expect("holder did not end");
        assert_eq!(out.status.code(), Some(0), "{out:?}");
    }
    assert!(
        reap.1.iter().all(|f| ended(f)),
        "a held command outlived its wrapper"
    );
    super::wait(|| home.marks().is_empty());
    for entry in fs::read_dir(home.pool()).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".lock") {
            assert!(!held(&entry.path()), "{name} still held");
        }
    }
}

/// The hold entries, but each one's `child`, which its wrapper may still be recording.
fn held_entries(repo: &super::Repo) -> Vec<String> {
    repo.entries()
        .iter()
        .map(|entry| {
            let fields = entry.as_object().unwrap().iter();
            let kept: Vec<_> = fields.filter(|(key, _)| *key != "child").collect();
            format!("{kept:?}")
        })
        .collect()
}

/// A refusal places nothing that outlives it: a live hold another command took
/// before stays exactly as it was, and the daemon stays held by that one alone.
#[test]
fn refusal_keeps_the_prior_hold_and_adds_none() {
    let mut repo = super::Repo::new();
    let config = repo.home.join(".config/squeal/config.json");
    fs::write(&config, r#"{"capacity":{"hostSlots":2}}"#).unwrap();
    repo.start();
    let flag = repo.home.join("hold-prior");
    fs::write(&flag, "").unwrap();
    let mut reap = Reap(
        vec![
            repo.cli()
                .args(["hold", "--max", "30s", "--", "sh", "-c", HOLD])
                .arg(&flag)
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        ],
        vec![flag.clone()],
    );
    super::wait(|| {
        repo.entries().len() == 1
            && repo.marks().len() == 1
            && repo
                .observation()
                .is_some_and(|o| o["held"].as_bool() == Some(true))
    });
    if cfg!(target_os = "linux") {
        // The wrapper records its child after the entry appears: let that settle first.
        super::wait(|| repo.entries()[0]["child"]["pid"].as_i64().is_some());
    }
    let before = (held_entries(&repo), repo.marks());
    fs::remove_file(&config).unwrap();
    symlink("/dev/null", &config).unwrap();
    let out = repo
        .cli()
        .args(["exec", "--", "touch", "ran"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(125), "{out:?}");
    // Only this command's fate: the other command's hold stays, as the checks below show.
    let err = String::from_utf8_lossy(&out.stderr);
    let refused = format!(
        "squeal exec: `touch ran` did not start: personal settings file {} is a character device",
        config.display()
    );
    assert!(err.lines().any(|l| l.starts_with(&refused)), "{err}");
    assert!(!err.contains("nothing is on hold"), "{err}");
    eprintln!("refusal beside a prior hold: {err}");
    assert!(!repo.root.join("ran").exists());
    assert_eq!((held_entries(&repo), repo.marks()), before);
    assert_eq!(repo.observation().unwrap()["held"].as_bool(), Some(true));
    let holder = reap.0.pop().unwrap();
    release(&flag);
    let out = within(holder, Duration::from_secs(10)).expect("holder did not end");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(ended(&flag));
    super::wait(|| {
        repo.entries().is_empty()
            && repo.marks().is_empty()
            && repo
                .observation()
                .is_some_and(|o| o["held"].as_bool() == Some(false))
    });
}
