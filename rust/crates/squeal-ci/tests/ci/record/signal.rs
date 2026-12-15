use super::*;

#[test]
fn forwards_signals() {
    if let Ok(child) = std::env::var("SQUEAL_TEST_FORWARD_SCRIPT") {
        let root = std::env::current_dir().unwrap();
        let exe = script(
            &root,
            &format!(
                "\"{}\" --exact ci::record::endpoint_entry --nocapture --quiet | sed -n '/^{{/p'",
                std::env::current_exe().unwrap().display()
            ),
        );
        let (code, _, _) = run_with_exe(&args(&["--", "python3", "-c", &child]), &root, &exe);
        std::process::exit(code);
    }
    let tmp = tempfile::tempdir().unwrap();
    let out = Command::new("python3")
        .current_dir(tmp.path())
        .args(["-c", include_str!("forward.py")])
        .arg(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "ci::record::signal::forwards_signals",
            "--nocapture",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}

#[test]
fn signalled_child_and_non_executable_command() {
    let dir = tempfile::tempdir().unwrap();
    let run = |a: &[&str]| run_cli(&args(a), dir.path());
    fs::write(dir.path().join("blocked"), "exit 0").unwrap();
    assert_eq!(run(&["--", "./blocked"]).0, 126);
    assert_eq!(run(&["--", "sh", "-c", "kill -TERM $$"]).0, 143);
}

#[test]
fn last_waiter_restores_the_original_disposition() {
    use std::os::unix::process::ExitStatusExt;
    if std::env::var_os("SQUEAL_TEST_CONCURRENT_RECORD").is_none() {
        let tmp = tempfile::tempdir().unwrap();
        let out = Command::new(std::env::current_exe().unwrap())
            .current_dir(tmp.path())
            .env("SQUEAL_TEST_CONCURRENT_RECORD", "yes")
            .args([
                "--exact",
                "ci::record::signal::last_waiter_restores_the_original_disposition",
            ])
            .output()
            .unwrap();
        assert_eq!(out.status.signal(), Some(libc::SIGTERM), "{out:?}");
        // Only the final self-signal may end this process, not the first one.
        assert!(tmp.path().join("finished").exists());
        return;
    }
    let run = |cmd: &[&str]| run_cli(&args(cmd), Path::new(".")).0;
    let child = std::thread::spawn(move || {
        run(&[
            "--",
            "python3",
            "-c",
            r#"
import signal, sys, time
signal.signal(signal.SIGTERM, lambda *_: sys.exit(37))
open('ready', 'w').close()
time.sleep(10)"#,
        ])
    });
    let start = std::time::Instant::now();
    while !Path::new("ready").exists() {
        assert!(start.elapsed().as_secs() < 10);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(run(&["--", "./missing"]), 127);
    assert_eq!(run(&["--", "true"]), 0);
    let signal = || {
        Command::new("kill")
            .args(["-TERM", &std::process::id().to_string()])
            .status()
            .unwrap()
    };
    assert!(signal().success());
    assert_eq!(child.join().unwrap(), 37);
    fs::write("finished", "").unwrap();
    signal();
    panic!("the signal disposition was not restored");
}
