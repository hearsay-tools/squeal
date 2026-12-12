//! `squeal ps --json`, `squeal ps --repo --json` and `squeal ps --locks [--repo] [--json]`
//! (spec 014 D1, spec 021 D5; spec 032 Wave 3c, row 032-23): `squeal_ps::command::ps_command`
//! with the host's sources, as `psCommand` (`src/cli/ps.ts`) takes them from Node:
//!
//! - the platform's source (`/proc` at `/` on Linux, `ps` on macOS) and its name as
//!   `process.platform` spells it;
//! - `performance.now` (a monotonic clock) and the wait (a sleep);
//! - the temp directory `/tmp`, `process.getuid()` and `os.homedir()`;
//! - Docker's `docker ps` with its 3 s bound, and signal 0 for a container's owner;
//! - what `readCheckouts` reads: `XDG_CACHE_HOME`, `readProcStat` and the PID namespace (from
//!   `squeal-presence`, which `squeal-ps` cannot depend on), signal 0 and ICU's collation.
//!
//! The text form of the snapshot (`render.ts`) is not in this build.

use std::cmp::Ordering;
use std::time::{Duration, Instant};

use squeal_code::Collation;
use squeal_json::JsString;
use squeal_ps::command::{PsCommandOptions, PsIo, ps_command};
use squeal_ps::model::checkouts::CheckoutReads;
use squeal_ps::model::checkouts::marker::{LeaseHost, ProcStat};
use squeal_ps::model::containers::{SignalRefusal, list_managed_containers, pid_alive};
use squeal_ps::snapshot::ContainerLister;
use squeal_ps::{PsSource, host_source, run_bounded};

use crate::Io;

/// `PS_MS`: how long `docker ps` may take before `squeal ps` goes on without it.
const DOCKER_MS: Duration = Duration::from_millis(3_000);
/// `execFile`'s default `maxBuffer`.
const DOCKER_MAX_BUFFER: u64 = 1024 * 1024;

/// `squeal ps <args>`.
pub fn ps(args: &[String], io: &mut Io<'_>) -> u8 {
    let source = host_source();
    let started = Instant::now();
    let mono = move || started.elapsed().as_secs_f64() * 1000.0;
    let wait = |ms: f64| std::thread::sleep(Duration::from_secs_f64(ms.max(0.0) / 1000.0));
    let home_dir = home_dir;
    let namespace = squeal_presence::host::pid_namespace();
    let stat = |pid: f64| -> Result<Option<ProcStat>, ()> {
        let stat =
            squeal_presence::host::read_proc_stat(&squeal_json::number(pid)).map_err(|_| ())?;
        Ok(stat.map(|s| ProcStat {
            start_time: s.start_time,
            state: JsString::from(s.state),
        }))
    };
    let collation = Collation::from_env(|name| (io.env)(name));
    let compare = |a: &str, b: &str| -> Ordering { collation.compare(a, b) };
    let xdg_cache_home = (io.env)("XDG_CACHE_HOME");
    let checkouts = CheckoutReads {
        xdg_cache_home: xdg_cache_home.as_deref(),
        home_dir: &home_dir,
        host: LeaseHost {
            namespace: namespace.as_deref(),
            stat: &stat,
            signal: &signal,
        },
        compare: &compare,
    };
    let containers: ContainerLister<'_> = Box::new(|| {
        let mut run = |args: &[String]| {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            run_bounded("docker", &args, DOCKER_MS, DOCKER_MAX_BUFFER)
        };
        list_managed_containers(&mut run, &|pid| pid_alive(pid, &signal))
    });
    // The Node a Codex hook runs, as `process.versions.node` names the one TypeScript ran on.
    let node_version = std::cell::OnceCell::new();
    let node = || node_version.get_or_init(node_on_path).clone();
    let cwd = io.cwd.to_string_lossy().into_owned();
    let now = io.now;
    let clock = move || now;
    let mut ps_io = PsIo {
        stdout: &mut *io.stdout,
        stderr: &mut *io.stderr,
        cwd: &cwd,
        env: io.env,
        now: &clock,
    };
    let options = PsCommandOptions {
        platform: platform(),
        source: source.as_deref().map(|s| s as &dyn PsSource),
        mono: &mono,
        wait: &wait,
        temp_dir: "/tmp",
        uid: f64::from(uid()),
        home_dir: &home_dir,
        containers: Some(containers),
        checkouts: &checkouts,
        node: &node,
    };
    let code = ps_command(args, &mut ps_io, options);
    let _ = io.stdout.flush();
    code
}

/// How long `node --version` may take.
const NODE_MS: Duration = Duration::from_millis(3_000);

/// `node --version` of the `node` on `PATH`, without its `v`; `None` when there is none, it
/// fails, or it prints no version (then every runtime's Node floor counts as met).
fn node_on_path() -> Option<String> {
    let out = run_bounded("node", &["--version"], NODE_MS, 4096)?;
    let version = out.trim().strip_prefix('v')?;
    let plain = !version.is_empty()
        && version
            .split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    plain.then(|| version.to_owned())
}

/// `process.platform`: Rust's `macos` and `windows` are Node's `darwin` and `win32`.
fn platform() -> &'static str {
    match std::env::consts::OS {
        "macos" => "darwin",
        "windows" => "win32",
        other => other,
    }
}

/// `process.getuid()`.
#[allow(unsafe_code)] // One libc call without arguments.
fn uid() -> u32 {
    // SAFETY: `getuid` takes nothing, always succeeds and touches no memory.
    unsafe { libc::getuid() }
}

/// Signal 0, as `process.kill(pid, 0)` sends it: `ESRCH` no process, `EPERM` one that refused.
#[allow(unsafe_code)] // One libc call with plain integer arguments.
fn signal(pid: i32) -> Result<(), SignalRefusal> {
    // SAFETY: `kill` with signal 0 sends nothing; it reads no memory of this process.
    if unsafe { libc::kill(pid, 0) } == 0 {
        return Ok(());
    }
    match std::io::Error::last_os_error().raw_os_error() {
        Some(libc::ESRCH) => Err(SignalRefusal::NoProcess),
        Some(libc::EPERM) => Err(SignalRefusal::NotPermitted),
        _ => Err(SignalRefusal::Other),
    }
}

/// `os.homedir()` where `HOME` is unset or empty: libuv's `uv_os_homedir` then reads the
/// password database; `""` when it has no entry.
#[allow(unsafe_code)] // `getpwuid_r` into buffers this function owns.
fn home_dir() -> String {
    let mut buffer = vec![0_u8; 4096];
    // SAFETY: `passwd` is plain old data; zeroed is a valid value, and the call only writes it.
    let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
    let mut found: *mut libc::passwd = std::ptr::null_mut();
    // SAFETY: every pointer is to memory owned here and valid for the call; `buffer`'s length
    // is the one passed.
    let failed = unsafe {
        libc::getpwuid_r(
            libc::getuid(),
            &mut entry,
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            &mut found,
        )
    };
    if failed != 0 || found.is_null() || entry.pw_dir.is_null() {
        return String::new();
    }
    // SAFETY: `pw_dir` points into `buffer`, a NUL-terminated string `getpwuid_r` wrote.
    let dir = unsafe { std::ffi::CStr::from_ptr(entry.pw_dir) };
    dir.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_platform_as_node_does() {
        let expected = if cfg!(target_os = "macos") {
            "darwin"
        } else {
            std::env::consts::OS
        };
        assert_eq!(platform(), expected);
    }

    #[test]
    fn node_on_path_is_a_plain_version_or_none() {
        // The host may have no `node`; when it has one, the version is plain digits.
        if let Some(v) = super::node_on_path() {
            assert!(v.split('.').count() >= 2, "{v}");
        }
    }

    #[test]
    fn signal_zero_tells_a_live_pid_from_a_free_one() {
        assert_eq!(signal(std::process::id() as i32), Ok(()));
        // Past `pid_max` (at most 2^22 on Linux): no process has it.
        assert_eq!(signal(i32::MAX), Err(SignalRefusal::NoProcess));
    }

    #[test]
    fn reads_a_home_from_the_password_database() {
        assert!(home_dir().starts_with('/'), "{}", home_dir());
    }
}
