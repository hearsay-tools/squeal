//! Row 032-23: the built binary's `squeal ps --json` on the real host. A live host moves between
//! two runs, so this checks the shape, not bytes (the golden in `squeal-ps/tests/snapshot.rs`
//! checks those): the output parses as the snapshot's JSON with its keys in order, and it lists
//! a process this test started whose command line reads as a store process. Nothing of the
//! host's process list is printed or kept.

#![cfg(unix)]

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::sync::{PoisonError, RwLock};

use squeal_json::Value;

/// A stub is written under the write lock, and every process these tests start is started
/// under the read lock. A child forked while a stub is still open for writing holds it until the
/// child execs, and running the stub then fails with `ETXTBSY` (the 032-22 worker's N2
/// diagnosis). `spawn` returns once the child has exec'd, so the read lock covers the window.
/// The `squeal` binary, not this test, runs the `docker` stub, so the lock covers the spawn of
/// `squeal`.
static FORKS: RwLock<()> = RwLock::new(());

/// `command` started under the read lock of [`FORKS`].
fn start(command: &mut Command) -> Child {
    let _forks = FORKS.read().unwrap_or_else(PoisonError::into_inner);
    command.spawn().unwrap()
}

/// [`start`], its output collected as `Command::output` collects it.
fn run(command: &mut Command) -> Output {
    let child = start(command.stdout(Stdio::piped()).stderr(Stdio::piped()));
    child.wait_with_output().unwrap()
}

const KEYS: [&str; 17] = [
    "v",
    "at",
    "sampleMs",
    "platform",
    "memory",
    "host",
    "squeal",
    "repositories",
    "heldCommands",
    "orphans",
    "files",
    "unflaggedFiles",
    "flags",
    "unknown",
    "checkouts",
    "storeProcesses",
    // The binary lists Docker's managed containers, as `psCommand`'s default options do.
    "containers",
];

/// A scratch dir and a child that reads as `node <dir>/squeal.mjs store-process <dir>/repo/.git
/// --store code` (`storeProcessOf`), removed and killed on drop. Discovery reads the command line
/// of `node` processes only, so the child is `sh` run through a link named `node`.
struct StoreProcess {
    dir: PathBuf,
    child: Child,
}

impl StoreProcess {
    fn start() -> Self {
        let dir = std::env::temp_dir().join(format!("squeal-ps-binary-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let node = dir.join("node");
        let _ = fs::remove_file(&node);
        std::os::unix::fs::symlink("/bin/sh", &node).unwrap();
        // `; :` keeps the shell alive, so its own command line stays the one read.
        let child = start(
            Command::new(&node)
                .args(["-c", "sleep 120; :"])
                .arg(dir.join("squeal.mjs"))
                .args(["store-process"])
                .arg(dir.join("repo/.git"))
                .args(["--store", "code"]),
        );
        Self { dir, child }
    }
}

impl Drop for StoreProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn keys(v: &Value) -> Vec<String> {
    match v {
        Value::Object(o) => o
            .iter()
            .map(|(k, _)| k.to_string_lossy().into_owned())
            .collect(),
        other => panic!("not an object: {}", kind(other)),
    }
}

fn kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Int(_) | Value::Real(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn number(v: &Value) -> f64 {
    match v {
        Value::Int(n) => *n as f64,
        Value::Real(n) => *n,
        other => panic!("not a number: {}", kind(other)),
    }
}

#[test]
fn ps_json_reads_the_host_and_finds_this_tests_process() {
    let store = StoreProcess::start();
    let output = run(Command::new(env!("CARGO_BIN_EXE_squeal"))
        .args(["ps", "--json"])
        .current_dir(&store.dir));
    // 0 without a flag, 1 with any: either is an answer; the host decides which.
    let code = output.status.code();
    assert!(matches!(code, Some(0 | 1)), "exit {code:?}");
    assert!(output.stderr.is_empty(), "stderr is not empty");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.ends_with("}\n"), "one JSON line");
    let snapshot = squeal_json::parse(text.trim_end()).expect("JSON");
    assert_eq!(keys(&snapshot), KEYS, "the snapshot's keys, in order");
    assert_eq!(number(&snapshot["v"]), 1.0, "the shape version");
    // The window as measured: the 2 s wait and the reads around it.
    let sample = number(&snapshot["sampleMs"]);
    assert!((2_000.0..10_000.0).contains(&sample), "sampleMs {sample}");
    let platform = if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    };
    assert_eq!(snapshot["platform"], platform);
    for key in [
        "repositories",
        "heldCommands",
        "orphans",
        "files",
        "unknown",
        "checkouts",
        "containers",
    ] {
        assert_eq!(kind(&snapshot[key]), "array", "{key}");
    }
    assert_eq!(kind(&snapshot["host"]), "object");
    assert_eq!(
        (number(&snapshot["flags"]) > 0.0),
        code == Some(1),
        "exit 1 exactly when a flag holds"
    );
    let Value::Array(stores) = &snapshot["storeProcesses"] else {
        panic!("storeProcesses is no list");
    };
    let pid = f64::from(store.child.id());
    let ours: Vec<&Value> = stores.iter().filter(|s| number(&s["pid"]) == pid).collect();
    assert_eq!(ours.len(), 1, "this test's store process is listed once");
    assert_eq!(keys(ours[0]), ["pid", "file", "commonDir"]);
    assert_eq!(ours[0]["file"], "code");
    let common = store.dir.join("repo/.git");
    assert_eq!(ours[0]["commonDir"], common.to_str().unwrap());
}

#[cfg(target_os = "linux")]
#[test]
fn ps_locks_json_parses() {
    let output = run(Command::new(env!("CARGO_BIN_EXE_squeal"))
        .args(["ps", "--locks", "--json"])
        .current_dir(std::env::temp_dir()));
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8(output.stdout).unwrap();
    let locks = squeal_json::parse(text.trim_end()).expect("JSON");
    assert_eq!(keys(&locks), ["version", "repositories"]);
    assert_eq!(kind(&locks["repositories"]), "array");
}

/// One managed container's `docker ps` row, as `ps_args`' format prints it.
const ROW: &str =
    "printf '0123456789abcdef\\tsqueal-fixture\\trunning\\twt-1\\tnode22\\tsha256:aa\\t1\\n'";

/// What `squeal ps --json` gave with a fixture `docker` first on `PATH`.
struct Ps {
    /// The names of the containers it listed.
    names: Vec<String>,
    /// How long the command took.
    elapsed: std::time::Duration,
    /// Whether the stub ran: its first line writes a marker. A `docker` that could not start
    /// reads as no containers, so a test expecting none checks this first.
    ran: bool,
}

/// The commands the platform's process source runs through `PATH`: macOS's runs `env`, which
/// finds `ps` on `PATH`, then `vm_stat` and `sysctl`; Linux's reads `/proc`.
const SOURCE_COMMANDS: &[&str] = if cfg!(target_os = "macos") {
    &["env", "ps", "vm_stat", "sysctl"]
} else {
    &[]
};

/// The directories of the host's `PATH` that hold [`SOURCE_COMMANDS`], the first holding each
/// as `execvp` finds it. None may hold a `docker`: a `PATH` of the stub's directory and these
/// keeps the source working and leaves no `docker` to fall through to but the stub.
fn source_dirs() -> Vec<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = Vec::new();
    for command in SOURCE_COMMANDS {
        let dir = std::env::split_paths(&path)
            .find(|d| d.join(command).is_file())
            .unwrap_or_else(|| panic!("no {command} on PATH"));
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    for dir in &dirs {
        assert!(
            fs::symlink_metadata(dir.join("docker")).is_err(),
            "{} holds a docker: the control could fall through to it",
            dir.display()
        );
    }
    dirs
}

/// Darwin runs `env ... ps` via PATH. Give the Docker tests a fixed table,
/// not a second live host probe. A daemon with no absolute root needs no
/// store, and makes the window follow its PID instead of skipping sample 2.
fn stub_table(dir: &std::path::Path) {
    let ps = dir.join("ps");
    let script = format!(
        "#!/bin/sh\necho sample >> ps.ran\n\
         echo '42001 1 1 {} 0 0:00.01 128 Tue Oct 20 12:00:00 2026 node squeal.mjs daemon'\n",
        squeal_presence::host::uid()
    );
    fs::write(&ps, script).unwrap();
    fs::set_permissions(&ps, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
}

/// `squeal ps --json` with a fixture `docker` (the shell `script`, with file mode `mode`) first
/// on `PATH`. With `alone`, `PATH` is the stub's directory and [`source_dirs`] only, so no other
/// `docker` is on it. `execFile` runs `docker` through `PATH`, so this is the production runner
/// and its bounds.
fn ps_with_stub(case: &str, script: &str, mode: u32, alone: bool) -> Ps {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path();
    let docker = dir.join("docker");
    let marker = dir.join("docker.ran");
    {
        let _writing = FORKS.write().unwrap_or_else(PoisonError::into_inner);
        if cfg!(target_os = "macos") {
            stub_table(dir);
        }
        let body = format!("#!/bin/sh\n: > docker.ran\n{script}\n");
        fs::write(&docker, body).unwrap();
        fs::set_permissions(&docker, std::os::unix::fs::PermissionsExt::from_mode(mode)).unwrap();
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut paths = vec![dir.to_owned()];
    if alone {
        paths.extend(source_dirs());
    } else {
        paths.extend(std::env::split_paths(&path));
    }
    let started = std::time::Instant::now();
    let output = run(Command::new(env!("CARGO_BIN_EXE_squeal"))
        .args(["ps", "--json"])
        .current_dir(dir)
        .env("PATH", std::env::join_paths(paths).unwrap()));
    let elapsed = started.elapsed();
    let ran = marker.exists();
    assert!(
        matches!(output.status.code(), Some(0 | 1)),
        "{case}: exit {:?}: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    if cfg!(target_os = "macos") {
        assert_eq!(
            fs::read_to_string(dir.join("ps.ran")).unwrap(),
            "sample\nsample\n",
            "{case}: expected both process-table samples"
        );
    }
    let text = String::from_utf8(output.stdout).unwrap();
    let snapshot = squeal_json::parse(text.trim_end()).expect("JSON");
    let Value::Array(containers) = &snapshot["containers"] else {
        panic!("{case}: containers is no list");
    };
    let names = containers
        .iter()
        .map(|c| match &c["name"] {
            Value::String(name) => name.to_string(),
            _ => panic!("{case}: a container without a name"),
        })
        .collect();
    Ps {
        names,
        elapsed,
        ran,
    }
}

/// [`ps_with_stub`] of an executable stub, which must have run.
fn ps_with_docker(case: &str, script: &str) -> Ps {
    let ps = ps_with_stub(case, script, 0o755, false);
    assert!(ps.ran, "{case}: the fixture docker never ran");
    ps
}

/// A stub that cannot start lists no containers too: the marker is what tells the two apart.
/// No other `docker` is on `PATH` (the stub's directory and [`source_dirs`]): `execvp` passes
/// over a file it may not run and would run a `docker` later on the host's `PATH`.
#[test]
fn the_marker_tells_a_docker_that_never_ran() {
    let ps = ps_with_stub("not-executable", ROW, 0o644, true);
    assert_eq!(ps.names, Vec::<String>::new());
    assert!(!ps.ran, "a stub without the execute bit cannot run");
}

/// Review wave-3c B3: `execFile`'s default `maxBuffer` (1 MiB) bounds stderr as it bounds
/// stdout; past it `dockerPs` gets `ERR_CHILD_PROCESS_STDIO_MAXBUFFER` and lists nothing.
#[test]
fn docker_output_past_execfiles_buffer_lists_no_containers() {
    let fixture = vec!["squeal-fixture".to_owned()];
    let quiet = format!("head -c 1048576 /dev/zero >&2\n{ROW}");
    assert_eq!(
        ps_with_docker("stderr-at", &quiet).names,
        fixture,
        "1 MiB of stderr is allowed"
    );
    let loud = format!("head -c 1048577 /dev/zero >&2\n{ROW}");
    assert_eq!(
        ps_with_docker("stderr-over", &loud).names,
        Vec::<String>::new()
    );
    let long = format!("{ROW}\nhead -c 1048577 /dev/zero | tr '\\0' '\\n'");
    assert_eq!(
        ps_with_docker("stdout-over", &long).names,
        Vec::<String>::new()
    );
}

/// Review wave-3c B3: `PS_MS` (3 s) holds when `docker` exits but leaves a child holding its
/// stdout: `execFile` answers at the deadline with what it read.
#[test]
fn a_docker_child_holding_stdout_does_not_hold_the_command() {
    // Only stdout stays open. If the holder cannot start, the 2 s sample
    // window alone must not count as waiting for the Docker deadline.
    let held = format!("{ROW}\n/bin/sleep 20 2>/dev/null &");
    let Ps { names, elapsed, .. } = ps_with_docker("held", &held);
    assert_eq!(names, ["squeal-fixture"]);
    assert!(
        (3.0..12.0).contains(&elapsed.as_secs_f64()),
        "took {elapsed:?}"
    );
}

/// Review wave-3c r2 B3: Node's decoder flushes `E2 82` at stderr's end as one U+FFFD, so
/// 1,048,575 `a` and it are 1,048,578 decoded bytes: `ERR_CHILD_PROCESS_STDIO_MAXBUFFER`, and
/// `dockerPs` lists nothing.
#[test]
fn an_incomplete_utf8_end_of_dockers_stderr_counts_against_the_buffer() {
    let tail =
        format!("head -c 1048575 /dev/zero | tr '\\0' a >&2\nprintf '\\342\\202' >&2\n{ROW}");
    assert_eq!(
        ps_with_docker("stderr-utf8-end", &tail).names,
        Vec::<String>::new()
    );
}

/// Review wave-3c r2 B3: a `docker` still running at `PS_MS` (3 s) that exits 0 on `SIGTERM`:
/// `execFile` calls back with no error and the row it wrote, so TypeScript lists it.
#[test]
fn a_docker_that_exits_0_on_sigterm_at_the_deadline_is_listed() {
    let script = format!("trap 'exit 0' TERM\n{ROW}\nwhile :; do sleep 0.1; done");
    let Ps { names, elapsed, .. } = ps_with_docker("term-0", &script);
    assert_eq!(names, ["squeal-fixture"]);
    assert!(
        elapsed < std::time::Duration::from_secs(12),
        "took {elapsed:?}"
    );
}

#[test]
fn text_snapshot_and_usage_are_distinct() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = scratch.path();
    fs::create_dir(dir.join(".git")).unwrap();
    let ps = |args: &[&str]| {
        run(Command::new(env!("CARGO_BIN_EXE_squeal"))
            .current_dir(dir)
            .env("HOME", dir)
            .arg("ps")
            .args(args))
    };
    let text = ps(&["--repo", "--full"]);
    assert!(matches!(text.status.code(), Some(0 | 1)), "{text:?}");
    let out = String::from_utf8(text.stdout).unwrap();
    assert!(
        out.starts_with("squeal ps · 0 daemons, 0 test processes · "),
        "{out}"
    );
    assert!(out.contains("\nHost    load ") && out.contains("\nSqueal  CPU "));
    assert!(out.contains("\nNo Squeal daemon runs.\n"));
    assert!(out.contains("\nFiles that never get a flag: "));
    assert_eq!(ps(&["--full", "--locks"]).status.code(), Some(2));
}

mod native;
