//! The shell around each payload in a container.
use super::preflight::EXECUTABLE;
use squeal_wire::leftovers::{Mark, VARIABLE};
use std::path::Path;

/// 1 s of TERM, as `Mark::end` gives, then KILL. Its marks are found by one
/// `grep`, which leaves out the shell and itself: neither has the variable. A
/// container without a `grep` ends nothing. A cut run takes its container along.
const SWEEP: &str = concat!(
    r#"n=0; while p=$(command -p grep -lF "$own" /proc/[0-9]*/environ 2>/dev/null); "#,
    r#"[ -n "$p" ] && [ "$n" -lt 60 ]; do "#,
    r#"case "$n" in 0) s=TERM ;; 5?) s=KILL ;; *) s= ;; esac; "#,
    r#"for f in $p; do f=${f#/proc/}; [ -z "$s" ] || kill -s "$s" "${f%/environ}" 2>/dev/null; done; "#,
    r#"n=$((n+1)); command -p sleep 0.02 2>/dev/null || { command -p sleep 1; n=$((n+49)); }; done; "#,
);

/// The mark of a run in a container. `SWEEP` finds it as a piece of text, and
/// runs go on beside each other there: the end keeps `run-1` out of `run-10`.
pub fn mark(root: &Path, lane: &str, run: &str) -> Mark {
    Mark::of_run(root, lane, &format!("{run}."))
}

/// The words of a mark are the daemon's own. Any other never becomes source.
fn own(mark: &Mark) -> Option<String> {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.:#".contains(&b);
    let own = format!("{VARIABLE}='{}'", mark.value());
    mark.value().bytes().all(plain).then_some(own)
}

/// Ends what a run left, where another process started its tests.
pub(super) fn sweep(mark: &Mark) -> Option<String> {
    Some(format!("own={}; {SWEEP}:", own(mark)?))
}

/// Docker can return the same code and stderr as the payload. Have the shell
/// already required by preflight record completion on the shared cache mount,
/// never in either payload log. The path is $0; all payload words stay argv.
/// Isolate the executable and interpreter probe from the payload's shell state.
pub(super) fn around(mark: Option<&Mark>) -> String {
    let (export, sweep) = mark.and_then(own).map_or(Default::default(), |own| {
        (format!("export {own}; "), format!("own={own}; {SWEEP}"))
    });
    format!(
        concat!(
            r#"if ({}); then ({}exec "$@"); code=$?; record=$code; {}"#,
            r#"else printf '%s is not executable inside the container\n' "$1" >&2; "#,
            r#"code=127; record=missing; fi; set -C; printf '%s' "$record" > "$0"; exit "$code""#,
        ),
        EXECUTABLE, export, sweep
    )
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    /// One goes with TERM, one only with KILL, and one is of another run.
    #[test]
    fn ends_the_processes_of_its_run_alone() {
        let dir = tempfile::tempdir().unwrap();
        let mark = |run| super::mark(dir.path(), "pytest", run);
        let mut other = Command::new("/bin/sleep");
        let mut other = (other.arg("60").env(VARIABLE, mark("run-10").value()))
            .spawn()
            .unwrap();
        let payload = r#"/bin/sleep 61 & echo $!; (trap '' TERM; exec /bin/sleep 62) & echo $!; /bin/sleep 0.1; exit 3"#;
        let status = dir.path().join("exit");
        let out = Command::new("/bin/sh")
            .args(["-c", &around(Some(&mark("run-1")))])
            .arg(&status)
            .args(["/bin/sh", "-c", payload])
            .stderr(Stdio::inherit())
            .output()
            .unwrap();
        let pids = String::from_utf8(out.stdout).unwrap();
        let alive = |pid: &str| {
            let cmd = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
            cmd.starts_with(b"/bin/sleep")
        };
        let left: Vec<_> = pids.lines().filter(|p| alive(p)).collect();
        let runs = other.try_wait().unwrap().is_none();
        other.kill().unwrap();
        other.wait().unwrap();
        assert_eq!((pids.lines().count(), left), (2, vec![]));
        assert!(runs, "of another run");
        assert_eq!(out.status.code(), Some(3));
        assert_eq!(std::fs::read_to_string(status).unwrap(), "3");
    }
}
