//! `CommandRunner` and its default, `runCommand` (`src/core/ps/source.ts`), and the `execFile`
//! that `dockerPs` (`containers.ts`) runs, both through `squeal-exec`'s one collector.

use std::ffi::OsStr;
use std::time::{Duration, Instant};

use squeal_exec::{Call, Ended, Policy, collect, output_text};

/// Runs a command and returns its standard output; `None` when it is missing, fails or times
/// out.
pub type CommandRunner = Box<dyn Fn(&str, &[&str]) -> Option<String>>;

/// `execFileSync`'s `timeout`.
const TIMEOUT: Duration = Duration::from_secs(2);
/// `execFileSync`'s `maxBuffer`: more output than this fails the run.
const MAX_BUFFER: u64 = 16 * 1024 * 1024;

const SYNC: Policy = Policy::exec_file_sync_stdout(TIMEOUT, MAX_BUFFER);

fn os_args<'a>(args: &[&'a str]) -> Vec<&'a OsStr> {
    args.iter().map(|a| OsStr::new(*a)).collect()
}

/// `runCommand`: `execFileSync` with no shell, no input, stderr ignored, 2 s and 16 MiB at
/// most; the output decoded as `utf8` (invalid bytes become U+FFFD). A command that exits other
/// than 0, is killed by a signal, is still holding stdout at 2 s or writes more than 16 MiB
/// gives `None`, as `execFileSync` throws for each.
pub fn run_command(command: &str, args: &[&str]) -> Option<String> {
    output_text(&Call::new(command, &os_args(args)), &SYNC)
}

/// Preserve the collector's outcome for the one fatal read (Darwin's process table).
/// Never put a command line or any captured bytes in a diagnostic.
pub(crate) fn table_command(sample: u8, command: &str, args: &[&str]) -> Result<String, String> {
    let args = os_args(args);
    let start = Instant::now();
    let result = collect(&Call::new(command, &args), &SYNC);
    let elapsed = start.elapsed();
    let got = result.map_err(|e| {
        format!(
            "sample {sample}: spawn/collect: {e}; no status, 0 bytes collected, elapsed {elapsed:?}"
        )
    })?;
    if let Some(bytes) = got.output(SYNC.node) {
        return Ok(String::from_utf8_lossy(bytes).into_owned());
    }
    let status = match got.ended {
        Ended::Exited(code) => format!("exit {code}"),
        Ended::Signalled => "killed by signal".into(),
    };
    Err(format!(
        "sample {sample}: {status}, {} bytes, elapsed {elapsed:?}, timeout={}, overflow={}, SIGTERM sent={}",
        got.stdout.len(),
        got.timed_out,
        got.overflowed,
        got.terminated
    ))
}

/// `execFile(command, args, { timeout, encoding: "utf8" })` with Node's default 1 MiB
/// `maxBuffer` on stdout and on stderr: the callback's `stdout` when its `error` is `null`
/// (`dockerPs`, 3 s).
pub fn exec_file(command: &str, args: &[&str], timeout: Duration) -> Option<String> {
    let args = os_args(args);
    output_text(&Call::new(command, &args), &Policy::exec_file(timeout))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn runs_without_a_shell_and_fails_as_exec_file_sync_throws() {
        assert_eq!(run_command("printf", &["a b\\n"]).as_deref(), Some("a b\n"));
        assert_eq!(
            run_command("sh", &["-c", "printf '\\377'"]).as_deref(),
            Some("\u{FFFD}")
        );
        assert_eq!(run_command("sh", &["-c", "echo out; exit 3"]), None);
        assert_eq!(run_command("squeal-no-such-command", &[]), None);
        assert_eq!(run_command("sleep", &["5"]), None);
        // `runCommand` ignores stderr, so no amount of it counts.
        let loud = "head -c 17000000 /dev/zero >&2; printf ok";
        assert_eq!(run_command("sh", &["-c", loud]).as_deref(), Some("ok"));
    }

    #[test]
    fn table_failure_keeps_the_sample_and_outcome_but_not_the_table() {
        let error = table_command(2, "sh", &["-c", "printf private; exit 7"]).unwrap_err();
        for field in [
            "sample 2",
            "exit 7",
            "7 bytes",
            "elapsed",
            "timeout=false",
            "overflow=false",
        ] {
            assert!(error.contains(field), "{error}");
        }
        assert!(!error.contains("private"));
        for (command, args, why) in [
            ("sh", &["-c", "kill -KILL $$"][..], "killed by signal"),
            ("squeal-no-such-command", &[], "spawn/collect"),
            ("sleep", &["5"], "timeout=true"),
            ("head", &["-c", "16777217", "/dev/zero"], "overflow=true"),
        ] {
            let error = table_command(1, command, args).unwrap_err();
            assert!(error.contains("sample 1"), "{error}");
            assert!(error.contains(why), "{error}");
        }
    }

    #[test]
    fn exec_file_keeps_dockers_bounds() {
        let short = Duration::from_millis(200);
        assert_eq!(exec_file("sleep", &["1"], short), None);
        // `docker ps` writing past 1 MiB to stderr fails as `ERR_CHILD_PROCESS_STDIO_MAXBUFFER`.
        let over = "head -c 1048577 /dev/zero >&2; printf row";
        assert_eq!(
            exec_file("sh", &["-c", over], Duration::from_secs(10)),
            None
        );
        let at = "head -c 1048576 /dev/zero >&2; printf row";
        assert_eq!(
            exec_file("sh", &["-c", at], Duration::from_secs(10)).as_deref(),
            Some("row")
        );
        // A wrapper whose child keeps stdout open answers at the deadline with what it read.
        let started = std::time::Instant::now();
        let held = exec_file("sh", &["-c", "sleep 3 & printf good"], short);
        assert_eq!(held.as_deref(), Some("good"));
        assert!(started.elapsed() < Duration::from_millis(1_500));
    }
}
