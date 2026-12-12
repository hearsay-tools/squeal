//! Row 032-18: the sources on the machine itself, with no TypeScript. On Linux, this process
//! through `/proc` at `/`: its row, arguments, memory and descriptors, a lock it holds as
//! `/proc/locks` names it, a socket it listens on as `ss -xle` gives it. On macOS (CI's
//! `macos-26` job), this process through one real `ps`, and the host reads. It reads no other
//! process's environment.

#![cfg(unix)]

mod common;

use std::os::unix::fs::MetadataExt;

use common::TempDir;
use squeal_ps::{PsSource, host_source, ticks_to_ms};

fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as f64
}

/// What both platforms give of this process and the host.
fn this_process(source: &dyn PsSource, own_uid: f64) {
    let pid = f64::from(std::process::id());
    let table = source.process_table(Some(&[pid]), None).expect("a table");
    let row = table.get(pid).expect("this process's row");
    assert_eq!(table.len(), 1);
    assert_eq!(row.ppid, f64::from(std::os::unix::process::parent_id()));
    assert_eq!(row.uid, Some(own_uid));
    let started = source.boot_time().expect("a boot time")
        + ticks_to_ms(row.start_ticks, source.clock_ticks());
    let now = now_ms();
    assert!(
        started <= now + 1000.0 && started > now - 3_600_000.0,
        "started {started}, now {now}"
    );
    let args = source.cmdline(pid).expect("its arguments");
    let exe = std::env::current_exe().unwrap();
    let name = exe.file_name().unwrap().to_string_lossy().into_owned();
    assert!(args[0].ends_with(&name), "{args:?} names {name}");
    assert!(source.memory(pid).expect("its memory").bytes > 0.0);
    let host = source.host();
    assert!(host.cpus >= 1.0);
    assert!(host.mem_total.is_some_and(|m| m > 0.0));
    assert!(host.load.is_some() && host.cpu_time.is_some());
}

#[cfg(target_os = "linux")]
#[test]
fn this_process_through_proc() {
    let dir = TempDir::new("live");
    let source = host_source().expect("a source on Linux");
    let own_uid = f64::from(std::fs::metadata("/proc/self").unwrap().uid());
    this_process(source.as_ref(), own_uid);
    let pid = f64::from(std::process::id());
    assert_eq!(
        source.mark_of(pid).is_some(),
        std::env::var_os("SQUEAL_DAEMON_CHILD").is_some()
    );
    assert_eq!(
        source.pid_namespace(),
        std::fs::read_link("/proc/self/ns/pid")
            .ok()
            .map(|l| l.to_string_lossy().into_owned())
    );

    // A lock this process holds, named in `/proc/locks` by the key `file_key` gives.
    let path = dir.path().join("held.lock");
    let file = std::fs::File::create(&path).unwrap();
    file.lock().unwrap();
    let key = source.file_key(&path).expect("a key");
    let fds = source.fds(pid).expect("its descriptors");
    assert!(
        fds.iter().any(|fd| fd == &path.to_string_lossy()),
        "{fds:?}"
    );
    let locks = source.locks().expect("/proc/locks");
    let held = locks.iter().find(|l| l.file == key).expect("its lock");
    assert_eq!(
        (held.kind.as_str(), held.pid, held.blocked),
        ("FLOCK", Some(pid), false)
    );
    file.unlock().unwrap();
    assert_eq!(source.file_key(&dir.path().join("missing")), None);

    // A socket it listens on, by its file's inode, where `ss` and unix_diag are there.
    let socket = dir.path().join("ipc");
    let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    let inode = std::fs::metadata(&socket).unwrap().ino() as f64;
    if let Some(listeners) = source.unix_listeners() {
        assert!(
            listeners.iter().any(|l| l.file_inode == inode),
            "{inode} in {listeners:?}"
        );
    }
}

#[cfg(target_os = "macos")]
#[test]
fn this_process_through_ps() {
    let dir = TempDir::new("live");
    let source = host_source().expect("a source on macOS");
    let own_uid = f64::from(std::fs::metadata(dir.path()).unwrap().uid());
    this_process(source.as_ref(), own_uid);
    let host = source.host();
    assert!(host.mem_available.is_some(), "vm_stat read: {host:?}");
    assert!(source.locks().is_none() && source.pid_namespace().is_none());
}
