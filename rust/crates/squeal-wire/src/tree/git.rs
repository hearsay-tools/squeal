//! Git for a daemon worktree, not the CLI's Node-compatible `squeal-exec`.
//! Keep one deadline through stdin, both output pipes and exit. A git helper
//! can keep a pipe open after git exits, so do not join blocking readers.
#![allow(unsafe_code)]

use super::Tree;
use std::io::{self, ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::{ffi::OsStrExt, process::CommandExt};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

/// Git gave an engine no answer that it may use: it took too long, refused, or
/// warned that something is missing in what it says (032-1321). `WouldBlock` if
/// only a folder moved under it.
#[derive(Debug)]
pub struct NoAnswer(String);
impl std::fmt::Display for NoAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for NoAnswer {}
impl NoAnswer {
    pub fn is(e: &io::Error) -> bool {
        e.get_ref().is_some_and(|e| e.is::<Self>())
    }
}

/// Nothing but folders that went away between git's look at the name and the
/// one into the folder. What git left out is not there.
fn only_gone(said: &[u8]) -> bool {
    said.strip_suffix(b"\n").is_some_and(|said| {
        said.split(|&b| b == b'\n').all(|line| {
            line.starts_with(b"warning: could not open directory '")
                && line.ends_with(b"': No such file or directory")
        })
    })
}

/// Git refuses all the paths of a question for one behind a link. Who asks
/// leaves such paths out, so the link came since (032-1321).
fn beyond_link(output: &Output) -> bool {
    output.status.code() == Some(128)
        && output.stderr.starts_with(b"fatal: pathspec '")
        && output.stderr.ends_with(b"' is beyond a symbolic link\n")
}

impl Tree<'_> {
    pub(super) fn run(&self, args: &[&str], input: &[u8]) -> io::Result<Vec<u8>> {
        let output = self
            .command(args, input, usize::MAX)
            .map_err(|e| self.error(args[0], e))?;
        if output.status.success() || (args[0] == "config" && output.status.code() == Some(1)) {
            return Ok(output.stdout);
        }
        Err(self.error(
            args[0],
            io::Error::other(format!(
                "{}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            )),
        ))
    }

    pub(super) fn observe(&self, args: &[&str], input: &[u8]) -> io::Result<Vec<u8>> {
        self.observe_moving(args, input, false)
    }

    // Git can exit successfully after skipping unreadable directories or
    // ignore files. Such an answer cannot certify engine membership. `moving`:
    // but for the folders that were gone when git opened them.
    pub(super) fn observe_moving(
        &self,
        args: &[&str],
        input: &[u8],
        moving: bool,
    ) -> io::Result<Vec<u8>> {
        let output = self
            .command(args, input, 128 * 1024 * 1024)
            .map_err(|e| self.no_answer(args[0], e))?;
        let empty = args[0] == "check-ignore"
            && output.status.code() == Some(1)
            && output.stdout.is_empty();
        if output.stderr.is_empty() && (output.status.success() || empty) {
            return Ok(output.stdout);
        }
        let gone = output.status.success() && only_gone(&output.stderr);
        if gone && moving {
            return Ok(output.stdout);
        }
        let kind = if gone || beyond_link(&output) {
            ErrorKind::WouldBlock
        } else {
            ErrorKind::Other
        };
        let said = format!(
            "{}: {:?}",
            output.status,
            std::ffi::OsStr::from_bytes(&output.stderr)
        );
        Err(self.no_answer(args[0], io::Error::new(kind, said)))
    }

    fn no_answer(&self, verb: &str, e: io::Error) -> io::Error {
        let e = self.error(verb, e);
        io::Error::new(e.kind(), NoAnswer(e.to_string()))
    }

    fn error(&self, verb: &str, e: io::Error) -> io::Error {
        io::Error::new(
            e.kind(),
            format!("git {verb} in {}: {e}", self.root.display()),
        )
    }

    fn command(&self, args: &[&str], input: &[u8], max: usize) -> io::Result<Output> {
        if !self.root.is_absolute() || !self.git.is_absolute() || !self.temp_dir.is_absolute() {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "expected absolute root, git and temp directory",
            ));
        }
        let mut cmd = Command::new(self.git);
        cmd.current_dir(self.root)
            .env_clear()
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .env("TMPDIR", self.temp_dir)
            .env("GIT_OPTIONAL_LOCKS", "0")
            // `only_gone` reads the messages. Unlike `LC_ALL` it is nothing
            // to a filter that git starts.
            .env("LANGUAGE", "en");
        // A hook can carry the caller's repository into another worktree.
        for name in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_COMMON_DIR",
            "GIT_OBJECT_DIRECTORY",
        ] {
            cmd.env_remove(name);
        }
        let start = Instant::now();
        let mut child = cmd
            .args(args)
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let result = collect(&mut child, input, start, self.timeout, max);
        if result.is_err() {
            // SAFETY: this is our private group. collect never reaps its leader
            // on error, so the PID cannot have been reused for another child.
            unsafe {
                libc::killpg(child.id() as libc::pid_t, libc::SIGKILL);
            }
            // Reap off the caller's deadline, even for an uninterruptible child.
            std::thread::Builder::new().spawn(move || child.wait())?;
        }
        result
    }
}

fn descriptor(pipe: &Option<impl AsRawFd>, events: i16) -> libc::pollfd {
    libc::pollfd {
        fd: pipe.as_ref().map_or(-1, AsRawFd::as_raw_fd),
        events,
        revents: 0,
    }
}

fn receive(pipe: &mut Option<impl Read>, out: &mut Vec<u8>, limit: usize) -> io::Result<()> {
    let mut buf = [0; 16384];
    match pipe.as_mut().unwrap().read(&mut buf) {
        Ok(0) => *pipe = None,
        Ok(n) => out.extend_from_slice(&buf[..n.min(limit.saturating_sub(out.len()))]),
        Err(e) if e.kind() == ErrorKind::Interrupted => (),
        Err(e) => return Err(e),
    }
    Ok(())
}

fn collect(
    child: &mut Child,
    mut input: &[u8],
    start: Instant,
    timeout: Duration,
    max: usize,
) -> io::Result<Output> {
    let mut stdin = child.stdin.take().filter(|_| !input.is_empty());
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let mut out = Vec::new();
    let mut err = Vec::new();
    if let Some(pipe) = &stdin {
        // SAFETY: the owned write end stays open. POLLOUT does not guarantee
        // that all the paths for check-attr fit in the pipe at once.
        if unsafe { libc::fcntl(pipe.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) } == -1 {
            return Err(io::Error::last_os_error());
        }
    }
    loop {
        let left = timeout.saturating_sub(start.elapsed());
        if left.is_zero() {
            return Err(io::Error::new(
                ErrorKind::TimedOut,
                format!("timed out after {timeout:?}"),
            ));
        }
        let mut pipes = [
            descriptor(&stdin, libc::POLLOUT),
            descriptor(&stdout, libc::POLLIN),
            descriptor(&stderr, libc::POLLIN),
        ];
        if pipes.iter().all(|p| p.fd == -1) {
            if let Some(status) = child.try_wait()? {
                return Ok(Output {
                    status,
                    stdout: out,
                    stderr: err,
                });
            }
            std::thread::sleep(left.min(Duration::from_millis(1)));
            continue;
        }
        let ms = left.as_millis().clamp(1, i32::MAX as u128) as i32;
        // SAFETY: each fd is still owned here or -1 (ignored); poll writes
        // only the revents fields of this array. We are the only reader.
        if unsafe { libc::poll(pipes.as_mut_ptr(), pipes.len() as _, ms) } < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == ErrorKind::Interrupted {
                continue;
            }
            return Err(e);
        }
        if pipes[0].revents != 0 {
            match stdin.as_mut().unwrap().write(input) {
                Ok(0) => return Err(ErrorKind::WriteZero.into()),
                Ok(n) => input = &input[n..],
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => (),
                Err(e) => return Err(e),
            }
            if input.is_empty() {
                stdin = None;
            }
        }
        if pipes[1].revents != 0 {
            receive(&mut stdout, &mut out, usize::MAX)?;
            if out.len() > max {
                return Err(io::Error::new(
                    ErrorKind::InvalidData,
                    "git output limit exceeded",
                ));
            }
        }
        if pipes[2].revents != 0 {
            receive(&mut stderr, &mut err, 8192)?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn only_folders_that_went_away_leave_an_answer() {
        const GONE: &str = "warning: could not open directory 'a b/': No such file or directory\n";
        for (said, is) in [
            (GONE.to_owned(), true),
            (GONE.repeat(2), true),
            (String::new(), false),
            // Cut at the limit.
            (GONE.trim_end().to_owned(), false),
            (
                format!("{GONE}warning: unable to access '.gitignore': Permission denied\n"),
                false,
            ),
            (
                GONE.replace("No such file or directory", "Too many open files"),
                false,
            ),
        ] {
            assert_eq!(only_gone(said.as_bytes()), is, "{said}");
        }
    }

    #[test]
    fn git_refuses_a_path_behind_a_link_as_one_that_moved() {
        let dir = std::env::temp_dir().join(format!("squeal-beyond-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("real")).unwrap();
        std::os::unix::fs::symlink("real", dir.join("link")).unwrap();
        let tree = Tree {
            root: &dir,
            git: Path::new("/usr/bin/git"),
            env: &[],
            temp_dir: &dir,
            timeout: Duration::from_secs(20),
        };
        tree.observe(&["init", "-q"], &[]).unwrap();
        let ask = |path: &[u8]| tree.raw_ignored(path);
        assert!(ask(b"./real/x\0").unwrap().is_empty());
        let e = ask(b"./real/x\0./link/x\0").unwrap_err();
        assert!(NoAnswer::is(&e), "{e}");
        assert_eq!(e.kind(), ErrorKind::WouldBlock, "{e}");
        let e = ask(b"/etc/passwd\0").unwrap_err();
        assert!(NoAnswer::is(&e), "{e}");
        assert_eq!(e.kind(), ErrorKind::Other, "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn large_attribute_input_cannot_deadlock_with_output_or_a_stuck_reader() {
        let tmp = std::env::temp_dir();
        let tree = Tree {
            root: &tmp,
            git: Path::new("/bin/sh"),
            env: &[],
            temp_dir: &tmp,
            timeout: Duration::from_secs(5),
        };
        let input = b"src/file.ts\0".repeat(32_768);
        assert_eq!(tree.run(&["-c", "exec /bin/cat"], &input).unwrap(), input);
        let short = Tree {
            timeout: Duration::from_millis(150),
            ..tree
        };
        let err = short
            .run(&["-c", "exec /bin/sleep 15"], &input)
            .unwrap_err();
        assert_eq!(err.kind(), ErrorKind::TimedOut, "{err}");
    }
}
