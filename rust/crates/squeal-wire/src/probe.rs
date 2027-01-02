//! 032-1422, never merge: one line for each step, in `$HOME/probe.log`.
use std::{
    fmt::Display,
    fs::{File, OpenOptions},
    io::Write,
    sync::OnceLock,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn file() -> Option<&'static File> {
    static FILE: OnceLock<Option<File>> = OnceLock::new();
    FILE.get_or_init(|| {
        // The daemon starts without HOME.
        let path = match std::env::var_os("SQUEAL_PROBE_LOG") {
            Some(path) => path.into(),
            None => std::path::Path::new(&std::env::var_os("HOME")?).join("probe.log"),
        };
        // Only where the measurement made it.
        OpenOptions::new().append(true).open(path).ok()
    })
    .as_ref()
}
/// Start in µs since 1970, µs that it took, process, name.
pub fn since(from: Instant, name: impl Display) {
    let Some(mut file) = file() else { return };
    let took = from.elapsed();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);
    let line = format!(
        "{} {} {} {name}\n",
        now.saturating_sub(took).as_micros(),
        took.as_micros(),
        std::process::id()
    );
    let _ = file.write_all(line.as_bytes());
}
pub struct Laps(Instant, &'static str);
impl Laps {
    pub fn new(of: &'static str) -> Self {
        Self(Instant::now(), of)
    }
    pub fn lap(&mut self, name: &str) {
        since(self.0, format_args!("{}.{name}", self.1));
        self.0 = Instant::now();
    }
}
