//! `CommandRunner` and its default, `runCommand` (`src/core/ps/source.ts`).

use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// Runs a command and returns its standard output; `None` when it is missing, fails or times
/// out.
pub type CommandRunner = Box<dyn Fn(&str, &[&str]) -> Option<String>>;

/// `execFileSync`'s `timeout`.
const TIMEOUT: Duration = Duration::from_secs(2);
/// `execFileSync`'s `maxBuffer`: more output than this fails the run.
const MAX_BUFFER: u64 = 16 * 1024 * 1024;

/// `runCommand`: no shell, no input, stderr dropped, 2 s at most; the output decoded as `utf8`
/// (invalid bytes become U+FFFD). A command that exits other than 0, is killed by a signal, runs
/// past 2 s or writes more than 16 MiB gives `None`, as `execFileSync` throws for each.
pub fn run_command(command: &str, args: &[&str]) -> Option<String> {
    run_bounded(command, args, TIMEOUT, MAX_BUFFER)
}

/// [`run_command`] with its own `timeout` and `maxBuffer`, as `execFile` takes them: `docker ps`
/// runs with 3 s and Node's default 1 MiB (`containers.ts`).
pub fn run_bounded(
    command: &str,
    args: &[&str],
    timeout: Duration,
    max_buffer: u64,
) -> Option<String> {
    let mut child = Command::new(command)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    // The reader takes one byte past the limit, so an output over it is told from one at it.
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout
            .take(max_buffer + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if started.elapsed() < timeout => thread::sleep(Duration::from_millis(5)),
            _ => break None,
        }
    };
    let Some(status) = status else {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    };
    // The commands run here (`ss`, `ps`, `vm_stat`, `sysctl`, `docker ps`) start no children of their own,
    // so the pipe closes when the command exits.
    let bytes = reader.join().ok()?.ok()?;
    if !status.success() || bytes.len() as u64 > max_buffer {
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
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
        let short = Duration::from_millis(200);
        assert_eq!(run_bounded("sleep", &["1"], short, 16), None);
        assert_eq!(
            run_bounded("printf", &["0123456789abcdef"], short, 16).as_deref(),
            Some("0123456789abcdef")
        );
        assert_eq!(
            run_bounded("printf", &["0123456789abcdefg"], short, 16),
            None
        );
    }
}
