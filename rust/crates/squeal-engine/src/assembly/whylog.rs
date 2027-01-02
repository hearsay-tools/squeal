//! PROBE ONLY: says what the engine does, in the file of SQUEAL_WHY.
use std::io::Write;
pub fn say(text: std::fmt::Arguments<'_>) {
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open("/home/runner/why.log") {
        let _ = f.write_all(format!("{at} {text}\n").as_bytes());
    }
}
