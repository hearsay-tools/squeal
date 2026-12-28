//! Throwaway (branch cez/60735288-own-repo-trace): one line per event.
use std::io::Write as _;
pub fn note(text: impl AsRef<str>) {
    static LOG: std::sync::Mutex<Option<std::fs::File>> = std::sync::Mutex::new(None);
    let Ok(mut log) = LOG.lock() else { return };
    if log.is_none() {
        std::panic::set_hook(Box::new(|info| {
            let trace = std::backtrace::Backtrace::force_capture();
            if let Ok(mut f) = std::fs::File::options().append(true).open("/home/user/trace.log") {
                let _ = writeln!(f, "PANIC {info}\n{trace}");
            }
        }));
        *log = std::fs::File::options()
            .append(true)
            .open("/home/user/trace.log")
            .ok();
    }
    if let Some(log) = log.as_mut() {
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let _ = writeln!(log, "{at} {}", text.as_ref());
    }
}

/// Milliseconds of each part of one piece of work.
pub struct Laps(std::time::Instant, String);
impl Laps {
    pub fn new(name: &str) -> Self {
        Self(std::time::Instant::now(), format!("  {name}:"))
    }
    pub fn lap(&mut self, name: &str) {
        use std::fmt::Write as _;
        let _ = write!(self.1, " {name} {}", self.0.elapsed().as_millis());
        self.0 = std::time::Instant::now();
    }
    pub fn end(self) {
        note(self.1);
    }
}
