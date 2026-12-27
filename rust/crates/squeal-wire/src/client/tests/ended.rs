//! What a stop says after it had to kill the host (032-993).
use super::*;
#[cfg(target_os = "linux")]
use std::os::unix::process::CommandExt;

/// This test binary again, for one test only.
#[cfg(target_os = "linux")]
fn again(test: &str) -> String {
    let exe = std::env::current_exe().unwrap();
    format!(
        "AGAIN=1 exec '{}' --exact client::tests::ended::{test} --nocapture --include-ignored",
        exe.display()
    )
}
#[cfg(target_os = "linux")]
fn is_again() -> bool {
    std::env::var_os("AGAIN").is_some()
}

/// A peer that starts `body`, says so, and then answers nothing.
#[cfg(target_os = "linux")]
fn silent(body: &str) -> Client {
    let mut client = peer(&format!("read -r a; {body}"));
    let ready = client.request(Method::Run, vec![], WAIT * 4).unwrap();
    ready.wait().unwrap();
    client
}

/// A process with many mapped pages, as a Vitest host of more than one GB. The
/// kernel needs about half a second to free them, and only then it is gone.
#[test]
#[ignore = "the host of the test below"]
#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
fn a_large_host() {
    if !is_again() {
        return;
    }
    // SAFETY: a private descriptor and new mappings that nothing reads.
    unsafe {
        let fd = libc::memfd_create(c"pages".as_ptr(), 0);
        assert_eq!(libc::ftruncate(fd, 1 << 28), 0);
        for _ in 0..192 {
            let flags = libc::MAP_SHARED | libc::MAP_POPULATE;
            let at = libc::mmap(std::ptr::null_mut(), 1 << 28, libc::PROT_READ, flags, fd, 0);
            assert_ne!(at, libc::MAP_FAILED);
        }
    }
    println!("\n{MARKER}{{\"id\":2,\"r\":true}}");
    std::thread::sleep(WAIT * 6);
}

#[test]
#[cfg(target_os = "linux")]
fn a_host_that_needs_a_moment_to_die_is_stopped() {
    silent(&again("a_large_host")).shutdown(SHORT).unwrap();
}

/// The first process of a container often collects no orphans.
#[test]
#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
fn a_dead_orphan_that_nobody_collects_is_not_left() {
    if !is_again() {
        let mut rerun = Command::new("/bin/sh");
        rerun.args([
            "-c",
            &again("a_dead_orphan_that_nobody_collects_is_not_left"),
        ]);
        let out = rerun.process_group(0).output().unwrap();
        assert!(out.status.success(), "{out:?}");
        return;
    }
    // SAFETY: sets one flag of this process, which runs only this test.
    unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1) };
    let client = silent(r#"/bin/sleep 30 & send '{"id":2,"r":true}'; read -r b; read -r c"#);
    client.shutdown(SHORT).unwrap();
}

#[test]
#[cfg(target_os = "linux")]
fn a_child_that_still_runs_is_an_error_with_its_name() {
    let client = silent(
        r#"/usr/bin/setsid /bin/sleep 4 & /bin/sleep .2; send '{"id":2,"r":true}'; read -r b; read -r c"#,
    );
    let start = Instant::now();
    let error = client.shutdown(SHORT).unwrap_err().to_string();
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "waits for no kill"
    );
    assert!(error.contains("PID ") && error.contains("sleep"), "{error}");
}

#[test]
fn a_child_that_ends_while_the_tree_is_read_has_no_children() {
    let mut child = Command::new("/bin/sh").args(["-c", ":"]).spawn().unwrap();
    let pid = child.id() as i32;
    child.wait().unwrap();
    assert_eq!(unix::descendants(pid, WAIT), Some(vec![pid]));
}
