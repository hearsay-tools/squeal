//! Native runner hosts (032 D14).
/// Bench only: a line with the time, if the file is there.
pub fn trace(label: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .append(true)
        .open("/home/user/results/trace.log")
    {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        let _ = f.write_all(format!("{:.2} {label}\n", now.as_secs_f64() * 1000.).as_bytes());
    }
}
pub mod container;
pub mod identity;
pub mod process;
pub mod pytest;
