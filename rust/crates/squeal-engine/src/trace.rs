//! Throwaway (branch cez/60735288-own-repo-trace): one line per event.
use std::io::Write as _;
pub fn note(text: impl AsRef<str>) {
    static LOG: std::sync::Mutex<Option<std::fs::File>> = std::sync::Mutex::new(None);
    let Ok(mut log) = LOG.lock() else { return };
    if log.is_none() {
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
