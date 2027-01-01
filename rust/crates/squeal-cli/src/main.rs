//! The `squeal` binary (spec 032 D1). Slice 1 (D10) adds commands: `squeal --version`, pathless
//! `squeal code [--json] [--changed | --told]` and pathless `squeal status [--full] [--notes]
//! [--json]` (rows 032-08, 032-22), and `squeal ps --json`, `--repo --json` and `--locks
//! [--repo] --json` (row 032-23). Row 032-283 adds `impact` and its hidden `reach` alias.

mod checks;
mod ci;
mod code;
mod code_gate;
mod daemon;
mod exec;
pub mod exec_ssh;
mod failed_runner;
mod failures;
mod help;
mod hold;
mod hook;
mod impact;
mod init;
mod lifecycle;
mod lint;
pub mod outage_text;
mod proof;
mod ps;
mod remote;
mod retry;
mod run;
mod serving;
mod setup;
mod status;
mod status_at;
mod status_wait;
mod test_names;
mod transfer;
mod update;
mod warmup;
mod why;

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// The repository's `package.json` version, read by `build.rs`.
const VERSION: &str = env!("SQUEAL_VERSION");

// The pools entries are shared with command help, not a second usage summary.
const HELP: &str = concat!(
    include_str!("help/reports.txt"),
    include_str!("help/commands.txt"),
    include_str!("help/pools.txt"),
    include_str!("help/runtime.txt"),
);

/// What a command reads and writes beside its arguments (`CliIo`).
pub struct Io<'a> {
    pub stdout: &'a mut dyn Write,
    pub stderr: &'a mut dyn Write,
    /// The directory the command runs in.
    pub cwd: PathBuf,
    /// One environment variable, `None` when unset.
    pub env: &'a dyn Fn(&str) -> Option<String>,
    /// The clock, epoch milliseconds: `SQUEAL_TEST_NOW_MS` when pinned (spec 032 D7).
    pub now: f64,
    /// When the binary started: a slow status call's timing counts from it.
    pub origin: Instant,
}

squeal_daemon::install_daemon_allocator!();

fn main() -> ExitCode {
    let origin = Instant::now();
    if let Err(e) = squeal_daemon::allocator::for_sqlite() {
        eprintln!("squeal: {e}");
        return ExitCode::FAILURE;
    }
    let Ok(args) = std::env::args_os()
        .skip(1)
        .map(std::ffi::OsString::into_string)
        .collect::<Result<Vec<_>, _>>()
    else {
        return ExitCode::from(unsupported(&mut io::stderr().lock()));
    };
    let env = |name: &str| std::env::var_os(name).map(|v| v.to_string_lossy().into_owned());
    let mut io = Io {
        stdout: &mut io::stdout(),
        stderr: &mut io::stderr(),
        cwd: std::env::current_dir().unwrap_or_default(),
        env: &env,
        now: clock(&env),
        origin,
    };
    ExitCode::from(run(&args, &mut io))
}

/// `withTestClock`: `SQUEAL_TEST_NOW_MS` when it is a whole number of milliseconds, else now.
fn clock(env: &dyn Fn(&str) -> Option<String>) -> f64 {
    let pinned = env("SQUEAL_TEST_NOW_MS")
        .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|v| v.parse::<f64>().ok());
    pinned.unwrap_or_else(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |d| d.as_millis() as f64)
    })
}

/// Runs the CLI on `args` (without the program name) and returns the exit code.
fn run(args: &[String], io: &mut Io<'_>) -> u8 {
    let (first, rest) = match args.split_first() {
        Some((first, rest)) => (first.as_str(), rest),
        None => ("--help", args),
    };
    let help = own_args(rest).iter().any(|a| a == "--help" || a == "-h");
    match first {
        "--help" | "-h" | "help" => {
            let _ = write!(io.stdout, "{HELP}");
            0
        }
        "--version" | "-v" => {
            // A closed stdout (`squeal --version | true`) is not a failure of the command.
            let _ = writeln!(io.stdout, "{VERSION}");
            0
        }
        // The retired development hook has a fixed refusal, even for non-UTF-8 paths.
        "hook" if rest.first().is_some_and(|s| s == "--scratch") => unsupported(io.stderr),
        _ if help => help::command(first, io),
        "hook"
        | "start"
        | "daemon"
        | "--serve-live"
        | "--serve-live-inherited"
        | "run"
        | "warmup"
        | "retry"
            if update::switching() =>
        {
            update::paused(first, rest, io)
        }
        "hook" if !rest.is_empty() => hook::run(rest, io),
        "daemon" => daemon::run(rest, io),
        "start" | "stop" | "remove" => lifecycle::run(first, rest, io),
        "update" => update::run(rest, io),
        "hold" | "exec" => hold::run(first, rest, io),
        "--serve-live" | "--serve-live-inherited" => daemon::child(first, rest, io),
        "code" => code::code(rest, io),
        "proof" => proof::run(rest, io),
        "failures" => failures::run(rest, io),
        "lint" => lint::run(rest, io),
        "why" => why::run(rest, io),
        "status" => {
            let origin = io.origin;
            status::status(rest, io, origin)
        }
        "ps" => ps::ps(rest, io),
        "export" | "import" => transfer::run(first, rest, io),
        "impact" | "reach" => impact::run(first, rest, io),
        "init" => init::run(rest, io),
        "setup" => setup::run(rest, io),
        "warmup" => warmup::run(rest, io),
        "codex-runtime" => init::codex::command(rest, io),
        "checks" => checks::run(rest, io),
        "run" => run::command(rest, io),
        "retry" => retry::command(rest, io),
        "ci" => ci::run(rest, io),
        "pools" | "remote" => remote::run(first, rest, io),
        "remote-tunnel" => remote::tunnel::run(rest, io),
        _ => help::unknown(first, io),
    }
}

fn unsupported(stderr: &mut dyn Write) -> u8 {
    let _ = writeln!(
        stderr,
        "squeal: this build answers only --version, pathless code and pathless status (spec 032 D10)"
    );
    2
}

/// The arguments before `--`.
fn own_args(rest: &[String]) -> &[String] {
    let end = rest.iter().position(|a| a == "--").unwrap_or(rest.len());
    &rest[..end]
}

#[cfg(test)]
mod tests {
    use super::{Io, VERSION, run};

    fn call(args: &[&str]) -> (u8, String, String) {
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let env = |_: &str| None;
        let mut io = Io {
            stdout: &mut out,
            stderr: &mut err,
            cwd: std::env::temp_dir(),
            env: &env,
            now: 0.0,
            origin: std::time::Instant::now(),
        };
        let code = run(&args, &mut io);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn prints_the_version_and_a_newline() {
        for flag in ["--version", "-v"] {
            assert_eq!(call(&[flag]), (0, format!("{VERSION}\n"), String::new()));
        }
    }

    #[test]
    fn refuses_what_it_does_not_answer_yet() {
        let (code, out, err) = call(&["hook"]);
        assert_eq!((code, out.as_str()), (2, ""));
        assert!(err.starts_with("squeal: unknown command \"hook\""), "{err}");
    }

    #[test]
    fn refuses_a_code_usage_error_on_stderr_alone() {
        let usage = "\n\nUsage: squeal code [<path>...] [--changed | --told] [--json]\n";
        assert_eq!(
            call(&["code", "--nope"]),
            (
                2,
                String::new(),
                format!("squeal code: unknown option \"--nope\"{usage}")
            )
        );
        assert_eq!(
            call(&["code", "--changed", "--json", "--told"]),
            (
                2,
                String::new(),
                format!("squeal code: --changed and --told do not combine{usage}")
            )
        );
    }

    #[test]
    fn outside_a_worktree_status_is_unavailable() {
        let (code, out, _) = call(&["code"]);
        assert_eq!(code, 1);
        assert!(out.ends_with("is not inside a git worktree\n"), "{out}");
    }
}
