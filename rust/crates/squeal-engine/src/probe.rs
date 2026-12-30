//! PROBE BRANCH ONLY (032-1220). Writes to /home/runner/probe.log if that file exists.
use std::io::Write;
use std::sync::OnceLock;
static OUT: OnceLock<Option<std::fs::File>> = OnceLock::new();
fn out() -> Option<&'static std::fs::File> {
    OUT.get_or_init(|| std::fs::OpenOptions::new().append(true).open("/home/runner/probe.log").ok()).as_ref()
}
pub fn cpu() -> u64 {
    if out().is_none() { return 0; }
    std::fs::read_to_string("/proc/thread-self/schedstat").ok()
        .and_then(|s| s.split(' ').next()?.parse().ok()).unwrap_or(0)
}
pub fn say(what: &str) {
    let Some(mut f) = out() else { return };
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
    let t = std::thread::current();
    let _ = f.write_all(format!("{at} {} {what}\n", t.name().unwrap_or("-")).as_bytes());
}
/// Says what took more than 20 ms of processor time on this thread.
pub fn timed<T>(what: &str, f: impl FnOnce() -> T) -> T {
    if out().is_none() { return f(); }
    let (c, w) = (cpu(), std::time::Instant::now());
    let r = f();
    let c = (cpu() - c) / 1_000_000;
    if c >= 20 { say(&format!("cpu {c} ms wall {} ms {what}", w.elapsed().as_millis())); }
    r
}
