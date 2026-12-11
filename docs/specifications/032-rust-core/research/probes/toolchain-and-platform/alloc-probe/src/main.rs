//! Throwaway probe: idle RSS after a burst, per global allocator.
//! Four worker threads each build about 64 MiB of small strings in a map,
//! keep one entry in ten, drop the rest, then park (a daemon's pool stays
//! alive). The main thread then sleeps and prints RSS from /proc/self/statm.
use std::collections::HashMap;
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(feature = "jemalloc")]
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

unsafe extern "C" {
    #[cfg(not(any(feature = "jemalloc", feature = "mimalloc")))]
    fn malloc_trim(pad: usize) -> i32;
    #[cfg(feature = "mimalloc")]
    fn mi_collect(force: bool);
    #[cfg(feature = "jemalloc")]
    fn _rjem_mallctl(
        name: *const std::ffi::c_char,
        oldp: *mut std::ffi::c_void,
        oldlenp: *mut usize,
        newp: *mut std::ffi::c_void,
        newlen: usize,
    ) -> i32;
}

/// The allocator's explicit "give memory back" call, from the main thread.
fn collect() {
    #[cfg(not(any(feature = "jemalloc", feature = "mimalloc")))]
    unsafe {
        malloc_trim(0);
    }
    #[cfg(feature = "mimalloc")]
    unsafe {
        mi_collect(true);
    }
    #[cfg(feature = "jemalloc")]
    unsafe {
        // MALLCTL_ARENAS_ALL is 4096.
        let name = c"arena.4096.purge";
        _rjem_mallctl(name.as_ptr(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), 0);
    }
}

fn rss_mib() -> f64 {
    let statm = std::fs::read_to_string("/proc/self/statm").unwrap();
    let pages: f64 = statm.split_whitespace().nth(1).unwrap().parse().unwrap();
    pages * 4096.0 / 1048576.0
}

fn main() {
    let name = if cfg!(feature = "jemalloc") {
        "jemalloc"
    } else if cfg!(feature = "mimalloc") {
        "mimalloc"
    } else {
        "system"
    };
    let label = std::env::var("PROBE_LABEL").unwrap_or_default();
    // PROBE_COLLECT_AT=<s>: call `collect` once at that second of the idle period.
    let collect_at: Option<u64> = std::env::var("PROBE_COLLECT_AT").ok().and_then(|v| v.parse().ok());
    let start = rss_mib();
    // PROBE_WORKER_COLLECT=1: each worker calls `collect` itself before it parks.
    let worker_collect = std::env::var("PROBE_WORKER_COLLECT").is_ok();
    // PROBE_KEEP=<n>: keep one entry in n (default 10); 0 keeps none.
    let keep: u64 = std::env::var("PROBE_KEEP").ok().and_then(|v| v.parse().ok()).unwrap_or(10);
    let done = Arc::new(Barrier::new(5));
    let mut handles = Vec::new();
    for t in 0..4u64 {
        let done = done.clone();
        handles.push(thread::spawn(move || {
            let mut map: HashMap<u64, String> = HashMap::new();
            let mut bytes = 0usize;
            let mut i = 0u64;
            while bytes < 64 << 20 {
                let len = 64 + ((i * 2654435761 + t) % 4000) as usize;
                map.insert(i, "x".repeat(len));
                bytes += len;
                i += 1;
            }
            map.retain(|k, _| keep != 0 && k % keep == 0);
            map.shrink_to_fit();
            if worker_collect {
                collect();
            }
            done.wait();
            // Park with the survivors alive, as a daemon's worker keeps its caches.
            thread::park();
            drop(map);
        }));
    }
    done.wait();
    let t0 = Instant::now();
    let mut line = format!("{name}{label} start={start:.0}");
    for at in [0u64, 1, 2, 5, 12, 20] {
        while t0.elapsed() < Duration::from_secs(at) {
            thread::sleep(Duration::from_millis(50));
        }
        if collect_at == Some(at) {
            collect();
            line.push_str(" collect");
        }
        line.push_str(&format!(" t{at}s={:.0}", rss_mib()));
    }
    println!("{line} MiB");
    for h in &handles {
        h.thread().unpark();
    }
    for h in handles {
        h.join().unwrap();
    }
}
