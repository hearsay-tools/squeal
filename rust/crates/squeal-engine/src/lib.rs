//! One worktree's validation state (032 D12).

pub mod assembly;
pub mod folder;
pub mod install;
pub mod keying;
pub mod listing;
pub mod outcomes;
pub mod paths;
pub mod revision;

#[macro_export]
macro_rules! trace1219 {
    ($($t:tt)*) => {{
        use std::io::Write as _;
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
        let line = format!("{at} {:?} {}\n", std::thread::current().id(), format!($($t)*));
        let _ = std::fs::OpenOptions::new().create(true).append(true).open("/tmp/trace1219.log").and_then(|mut f| f.write_all(line.as_bytes()));
    }};
}
