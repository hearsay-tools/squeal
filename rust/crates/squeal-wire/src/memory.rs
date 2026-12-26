//! 032-891. Who goes first when the memory of the machine runs out.
use std::{fs, path::Path};

/// Half of the memory: the kernel counts a process as that much larger.
const MORE: i32 = 500;
/// The kernel's own upper end.
const MOST: i32 = 1000;

/// Without this the kernel ends the largest process. That is often the daemon,
/// and then every worktree loses its results. A run that was ended can be done
/// again. What the child starts inherits the value.
///
/// Raising it needs no rights. If it fails, the child runs as it did before.
pub fn ends_before_us(pid: u32) {
    if cfg!(target_os = "linux") {
        let path = format!("/proc/{pid}/oom_score_adj");
        let own = fs::read_to_string(&path).ok();
        if let Some(own) = own.and_then(|s| s.trim().parse().ok()) {
            let _ = fs::write(path, raised(own).to_string());
        }
    }
}

/// How many processes the kernel has ended for lack of memory, on the whole
/// machine and in each of its containers. `vmstat` is `/proc/vmstat`.
pub fn ended(vmstat: &Path) -> Option<u64> {
    let text = fs::read_to_string(vmstat).ok()?;
    let count = text.lines().find_map(|l| l.strip_prefix("oom_kill "));
    count?.trim().parse().ok()
}

/// A daemon that the system protects does not protect the tests.
fn raised(own: i32) -> i32 {
    (own.max(0) + MORE).min(MOST)
}

#[test]
fn a_child_goes_first_whatever_the_daemon_has() {
    let all = [-1000, -500, 0, 200, 500, 700, 1000];
    assert_eq!(all.map(raised), [500, 500, 500, 700, 1000, 1000, 1000]);
}

#[test]
fn a_process_that_is_gone_is_no_error() {
    ends_before_us(u32::MAX);
}
