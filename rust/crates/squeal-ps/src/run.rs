//! `CommandRunner` and its default, `runCommand` (`src/core/ps/source.ts`), and the `execFile`
//! that `dockerPs` (`containers.ts`) runs, both through `squeal-exec`'s one collector.

use std::ffi::OsStr;
use std::time::Duration;

use squeal_exec::{Call, Policy, output_text};

/// Runs a command and returns its standard output; `None` when it is missing, fails or times
/// out.
pub type CommandRunner = Box<dyn Fn(&str, &[&str]) -> Option<String>>;

/// `execFileSync`'s `timeout`.
const TIMEOUT: Duration = Duration::from_secs(2);
/// `execFileSync`'s `maxBuffer`: more output than this fails the run.
const MAX_BUFFER: u64 = 16 * 1024 * 1024;

fn os_args<'a>(args: &[&'a str]) -> Vec<&'a OsStr> {
    args.iter().map(|a| OsStr::new(*a)).collect()
}

/// `runCommand`: `execFileSync` with no shell, no input, stderr ignored, 2 s and 16 MiB at
/// most; the output decoded as `utf8` (invalid bytes become U+FFFD). A command that exits other
/// than 0, is killed by a signal, is still holding stdout at 2 s or writes more than 16 MiB
/// gives `None`, as `execFileSync` throws for each.
pub fn run_command(command: &str, args: &[&str]) -> Option<String> {
    let args = os_args(args);
    output_text(
        &Call::new(command, &args),
        &Policy::exec_file_sync_stdout(TIMEOUT, MAX_BUFFER),
    )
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
