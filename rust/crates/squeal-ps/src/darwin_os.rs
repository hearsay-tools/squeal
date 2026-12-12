//! `DarwinOs` (`src/core/ps/darwin.ts`): the `node:os` reads of the macOS host, and [`MacOs`],
//! the machine's, read as libuv reads them.

/// One CPU's `times`, in milliseconds, as `os.cpus()` gives them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CpuMs {
    pub user: f64,
    pub nice: f64,
    pub sys: f64,
    pub idle: f64,
    pub irq: f64,
}

/// The `node:os` reads of the host.
pub trait DarwinOs {
    /// `os.loadavg()`.
    fn loadavg(&self) -> Vec<f64>;
    /// `os.totalmem()`.
    fn totalmem(&self) -> f64;
    /// `os.cpus()`, only each CPU's `times`.
    fn cpus(&self) -> Vec<CpuMs>;
    /// `os.availableParallelism()`.
    fn available_parallelism(&self) -> f64;
    /// `os.uptime()`: seconds since boot, whole seconds on macOS.
    fn uptime(&self) -> f64;
}

/// The machine's reads, as libuv makes them on macOS.
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Copy, Default)]
pub struct MacOs;

#[cfg(target_os = "macos")]
impl DarwinOs for MacOs {
    /// `uv_loadavg`: the `vm.loadavg` sysctl, through `getloadavg`; zeros when it fails.
    fn loadavg(&self) -> Vec<f64> {
        mac::loadavg().map_or_else(|| vec![0.0; 3], |avg| avg.to_vec())
    }

    /// `uv_get_total_memory`: `hw.memsize`; 0 when it fails.
    fn totalmem(&self) -> f64 {
        mac::sysctl_u64("hw.memsize").map_or(0.0, |n| n as f64)
    }

    /// `uv_cpu_info`: `host_processor_info`'s ticks times `1000 / sysconf(_SC_CLK_TCK)`, no
    /// `irq`; none when it fails (Node then gives an empty array).
    fn cpus(&self) -> Vec<CpuMs> {
        mac::cpus().unwrap_or_default()
    }

    fn available_parallelism(&self) -> f64 {
        std::thread::available_parallelism().map_or(1.0, |n| n.get() as f64)
    }

    /// `uv_uptime`: `time(NULL)` less `kern.boottime`'s seconds.
    fn uptime(&self) -> f64 {
        mac::uptime().unwrap_or(f64::NAN)
    }
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)] // libc calls, each with buffers this module owns and sizes it passes.
mod mac {
    use super::CpuMs;
    use std::ffi::CString;

    pub fn loadavg() -> Option<[f64; 3]> {
        let mut avg = [0.0f64; 3];
        // SAFETY: `avg` holds 3 doubles, the count passed.
        let n = unsafe { libc::getloadavg(avg.as_mut_ptr(), 3) };
        (n == 3).then_some(avg)
    }

    fn sysctl_raw<T: Copy>(name: &str) -> Option<T> {
        let name = CString::new(name).ok()?;
        // SAFETY: `T` is plain old data the kernel fills; zeroed is a valid value.
        let mut value: T = unsafe { std::mem::zeroed() };
        let mut size = std::mem::size_of::<T>();
        // SAFETY: `value` is writable for `size` bytes and `name` is NUL-terminated.
        let read = unsafe {
            libc::sysctlbyname(
                name.as_ptr(),
                (&mut value as *mut T).cast(),
                &mut size,
                std::ptr::null_mut(),
                0,
            )
        };
        (read == 0 && size == std::mem::size_of::<T>()).then_some(value)
    }

    pub fn sysctl_u64(name: &str) -> Option<u64> {
        sysctl_raw::<u64>(name)
    }

    pub fn uptime() -> Option<f64> {
        let boot: libc::timeval = sysctl_raw("kern.boottime")?;
        // SAFETY: `time` with a null pointer only returns the time.
        let now = unsafe { libc::time(std::ptr::null_mut()) };
        Some((now - boot.tv_sec) as f64)
    }

    #[allow(deprecated)] // `mach_host_self` and `mach_task_self_`: libc points to `mach2`.
    pub fn cpus() -> Option<Vec<CpuMs>> {
        // SAFETY: `sysconf` reads a constant.
        let ticks = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        if ticks <= 0 {
            return None;
        }
        let multiplier = (1000 / ticks) as f64;
        let mut count: libc::natural_t = 0;
        let mut info: libc::processor_info_array_t = std::ptr::null_mut();
        let mut info_count: libc::mach_msg_type_number_t = 0;
        // SAFETY: the out-parameters are valid; the kernel allocates `info` for this task.
        let read = unsafe {
            libc::host_processor_info(
                libc::mach_host_self(),
                libc::PROCESSOR_CPU_LOAD_INFO,
                &mut count,
                &mut info,
                &mut info_count,
            )
        };
        if read != libc::KERN_SUCCESS || info.is_null() {
            return None;
        }
        let loads = info.cast::<libc::processor_cpu_load_info>();
        let cpus = (0..count as usize)
            .map(|i| {
                // SAFETY: the kernel gave `count` entries at `info`.
                let ticks = unsafe { (*loads.add(i)).cpu_ticks };
                let at = |state: libc::c_int| f64::from(ticks[state as usize]) * multiplier;
                CpuMs {
                    user: at(libc::CPU_STATE_USER),
                    nice: at(libc::CPU_STATE_NICE),
                    sys: at(libc::CPU_STATE_SYSTEM),
                    idle: at(libc::CPU_STATE_IDLE),
                    irq: 0.0,
                }
            })
            .collect();
        let size = info_count as usize * std::mem::size_of::<libc::integer_t>();
        // SAFETY: `info` was allocated for this task with `info_count` integers.
        unsafe {
            libc::vm_deallocate(libc::mach_task_self(), info as libc::vm_address_t, size);
        }
        Some(cpus)
    }
}
