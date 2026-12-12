//! `hostLoad` (`src/core/retry/load.ts`): Node's `os.loadavg()[0]` and
//! `os.availableParallelism()`, as libuv reads them.

use squeal_states::HostLoad;

/// `hostLoad()`: the one-minute load average (`null` on Windows only; `0` where the platform's
/// reader fails, as Node's zeroed array) and the CPUs this process may run on.
pub fn host_load() -> HostLoad {
    HostLoad {
        one_minute: one_minute(),
        cpus: cpus(),
    }
}

/// `uv_loadavg` on Linux: the first of three numbers in `/proc/loadavg`, else `sysinfo`'s
/// `loads[0] / 65536`, else 0. The file is read through `squeal_ps::ProcRoot`, the one place
/// that names `/proc`.
#[cfg(target_os = "linux")]
fn one_minute() -> Option<f64> {
    let from_proc = squeal_ps::ProcRoot::host()
        .bytes("loadavg")
        .ok()
        .and_then(|bytes| {
            let text = String::from_utf8_lossy(&bytes);
            let fields: Vec<f64> = text
                .split_ascii_whitespace()
                .take(3)
                .map_while(|field| field.parse().ok())
                .collect();
            (fields.len() == 3).then(|| fields[0])
        });
    Some(from_proc.or_else(crate::sys::sysinfo_load).unwrap_or(0.0))
}

/// `uv_loadavg` elsewhere on Unix: the `vm.loadavg` sysctl, else 0.
#[cfg(all(unix, not(target_os = "linux")))]
fn one_minute() -> Option<f64> {
    Some(crate::sys::getloadavg().unwrap_or(0.0))
}

/// `process.platform === "win32"`: no load average.
#[cfg(not(unix))]
fn one_minute() -> Option<f64> {
    None
}

/// `availableParallelism()`: libuv's `uv_available_parallelism`, the CPUs in this process's
/// affinity mask on Linux (capped by a cgroup CPU quota), the online CPUs on macOS, at least 1.
/// Rust's `available_parallelism` reads the same; under a cgroup quota with a `cpu.weight` other
/// than 100 libuv also scales by the weight, which this does not (`NOTES.md`).
fn cpus() -> i64 {
    std::thread::available_parallelism().map_or(1, |n| n.get() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_load_and_at_least_one_cpu() {
        let load = host_load();
        assert!(load.cpus >= 1);
        if cfg!(unix) {
            let one = load.one_minute.expect("a load average on Unix");
            assert!(one.is_finite() && one >= 0.0);
        }
    }
}
