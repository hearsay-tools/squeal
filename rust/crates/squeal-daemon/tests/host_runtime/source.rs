//! Which CPU source the thread opens: this process's tree and host on
//! Linux, a tree without a host, none at all; and a source still opening is
//! not an absent one.

#[cfg(target_os = "linux")]
use std::time::Duration;

use squeal_daemon::host_pool::runtime::{CpuSource, Source};
use squeal_daemon::host_pool::thread::Health;
#[cfg(target_os = "linux")]
use squeal_daemon::host_pool::thread::Submitted;
use squeal_scheduler::{Allocation, Kind};

use crate::common::Runtime;
#[cfg(target_os = "linux")]
use crate::rig::offer;
use crate::rig::{ack, ask, config};
use crate::started::{ProcRoot, Started, cores};

#[cfg(target_os = "linux")]
#[test]
fn linux_reads_this_process_tree_and_host_and_states_cores() {
    let rt = Runtime::new("rt-linux");
    let mut s = Started::current(8);
    assert!(s.until(2_000, |x| x.source().is_some()));
    assert_eq!(s.x().source(), Some(Source::TreeAndHost));
    let mut a = s.admit();
    let mut c = config("a", 4);
    c.cpus = std::thread::available_parallelism().map_or(1, usize::from);
    assert_eq!(s.register(&a, &rt, c), Submitted::Queued);
    // A checkpoint (`Batch`) never reads the host, and two grants are under
    // half of four slots: both permits whatever the host or tree load.
    let tier = s.launch(&mut a, ask(Kind::Batch, 2, 1), 2, 3_000);
    assert_eq!(tier.expect("granted").allocation, Allocation::Local(2));
    let measured = cores(&rt, "a");
    assert!(
        measured.is_some_and(|c| c.is_finite() && c >= 0.0),
        "{measured:?}"
    );
    ack(&mut a, s.now());
    drop(a);
    assert_eq!(s.finish(3_000), Ok(Health::Ended));
}

/// `proc/<pid>/stat` is a FIFO, so the agent thread's factory blocks in its
/// first tree read until the test writes it: the source is still opening.
#[cfg(target_os = "linux")]
#[test]
fn a_source_still_opening_is_not_absent_and_limits_reach_the_first_turn() {
    use std::io::Write;

    let pr = ProcRoot::new("rt-fifo");
    let pid = std::process::id();
    let dir = pr.proc().join(pid.to_string());
    std::fs::create_dir(&dir).unwrap();
    let fifo = dir.join("stat");
    let made = std::process::Command::new("mkfifo").arg(&fifo).status();
    assert!(made.unwrap().success());
    let rt = Runtime::new("rt-fifo-pool");
    let mut s = Started::new(8, CpuSource::Proc(pr.path()));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(s.x().source(), None, "opening, not absent");
    assert_eq!(s.x().health(), Health::Starting);
    let mut a = s.admit();
    assert_eq!(s.register(&a, &rt, config("a", 4)), Submitted::Queued);
    let pending = offer(&mut a, s.now(), ask(Kind::Batch, 8, 1)).unwrap();
    assert!(pending.wait, "{pending:?}");
    assert_eq!(
        pending.most,
        Some(4),
        "the host cap, not the clone's 8, before any agent exists"
    );

    // Unblock the open, put the live file in the FIFO's place for every
    // later read, then answer this one.
    let mut writer = open_writer(&fifo, Duration::from_secs(5));
    let live = dir.join("stat.live");
    std::os::unix::fs::symlink(format!("/proc/{pid}/stat"), &live).unwrap();
    std::fs::rename(&live, &fifo).unwrap();
    writer
        .write_all(&std::fs::read(format!("/proc/{pid}/stat")).unwrap())
        .unwrap();
    drop(writer);
    assert!(s.until(2_000, |x| x.source().is_some()));
    assert_eq!(s.x().source(), Some(Source::Tree), "no proc/stat: no host");
    // Two grants are under half of four slots: both, whatever the tree.
    let tier = s.launch(&mut a, ask(Kind::Batch, 2, 1), 2, 3_000);
    assert_eq!(tier.expect("granted").allocation, Allocation::Local(2));
    assert_eq!(s.x().snapshot().counts.registrations, 1);
    assert_eq!(cores(&rt, "a"), Some(2.0), "one core per worker at first");
    ack(&mut a, s.now());
    drop(a);
    assert_eq!(s.finish(3_000), Ok(Health::Ended));
}

/// Opens the FIFO for writing without blocking: `ENXIO` until the factory's
/// read has it open, then the writer. A factory that never opens it (a
/// failure before its first tree read) fails the test at `within`, never
/// hangs it.
#[cfg(target_os = "linux")]
fn open_writer(fifo: &std::path::Path, within: Duration) -> std::fs::File {
    use std::os::unix::fs::OpenOptionsExt;

    let end = std::time::Instant::now() + within;
    loop {
        let opened = (std::fs::OpenOptions::new().write(true))
            .custom_flags(libc::O_NONBLOCK)
            .open(fifo);
        match opened {
            Ok(file) => return file,
            Err(e) if e.raw_os_error() == Some(libc::ENXIO) => {
                assert!(
                    std::time::Instant::now() < end,
                    "no reader opened the FIFO within {within:?}"
                );
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(e) => panic!("opening the FIFO: {e}"),
        }
    }
}

#[test]
fn no_source_and_an_unreadable_tree_run_without_a_gate_or_cores() {
    let empty = ProcRoot::new("rt-empty");
    for (label, cpu) in [
        ("rt-absent", CpuSource::Absent),
        ("rt-unreadable", CpuSource::Proc(empty.path())),
    ] {
        let rt = Runtime::new(label);
        let mut s = Started::new(4, cpu);
        assert!(s.until(2_000, |x| x.source().is_some()));
        assert_eq!(s.x().source(), Some(Source::Absent), "{label}");
        let mut a = s.admit();
        s.register(&a, &rt, config("a", 2));
        let tier = s.launch(&mut a, ask(Kind::Batch, 2, 1), 2, 3_000);
        assert_eq!(tier.expect("granted").allocation, Allocation::Local(2));
        let mark = crate::common::mark_json(&rt, "a").expect("a mark");
        assert_eq!(mark["grant"].as_i64(), Some(2));
        assert_eq!(cores(&rt, "a"), None, "{label}: no tree, no cores");
        ack(&mut a, s.now());
        drop(a);
        assert_eq!(s.finish(3_000), Ok(Health::Ended));
    }
}
