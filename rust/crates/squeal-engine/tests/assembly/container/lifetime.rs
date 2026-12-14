use super::*;

fn delayed(t: &Scratch, op: &str) -> WorktreeEngine {
    let mut reg = fixture(t);
    reg.close_timeout = Duration::from_millis(100);
    allow(t, true);
    fs::write(t.0.join(format!("delay-{op}")), "").unwrap();
    WorktreeEngine::start(reg, Seed::default(), 0).unwrap()
}
#[test]
fn quiet_retires_off_owner() {
    let t = Scratch::new("quiet");
    let mut e = delayed(&t, "rm");
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    let start = Instant::now();
    assert!(e.quiet().unwrap());
    assert!(
        start.elapsed() < Duration::from_millis(100),
        "{:?}",
        start.elapsed()
    );
    until(|| {
        pump(&mut e, 0);
        !t.0.join("live").exists()
    });
    e.shutdown().unwrap();
}
#[test]
fn shutdown_stops_discovery() {
    let t = Scratch::new("stop");
    let mut e = delayed(&t, "version");
    until(|| {
        pump(&mut e, 0);
        t.0.join("entered").exists()
    });
    let start = Instant::now();
    e.shutdown().unwrap();
    let calls = fs::read_to_string(t.0.join("calls")).unwrap();
    assert!(
        start.elapsed() < Duration::from_millis(200),
        "{:?} {calls}",
        start.elapsed()
    );
    assert_eq!(calls, "version\n");
    assert!(!t.0.join("live").exists());
    let pid = fs::read_to_string(t.0.join("entered")).unwrap();
    assert!(
        !Command::new("/bin/sh")
            .args(["-c", "kill -0 \"$1\" 2>/dev/null", "sh", pid.trim()])
            .status()
            .unwrap()
            .success()
    );
}
