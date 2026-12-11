//! The `squeal` binary (spec 032 D1). Slice 1 (D10) adds commands; today it answers
//! `squeal --version` as TypeScript does (`src/cli/main.ts`).

use std::io::{self, Write};
use std::process::ExitCode;

/// The repository's `package.json` version, read by `build.rs`.
const VERSION: &str = env!("SQUEAL_VERSION");

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = run(&args, &mut io::stdout().lock(), &mut io::stderr().lock());
    ExitCode::from(code)
}

/// Runs the CLI on `args` (without the program name) and returns the exit code.
fn run(args: &[String], stdout: &mut impl Write, stderr: &mut impl Write) -> u8 {
    match args.first().map(String::as_str) {
        Some("--version" | "-v") => {
            // A closed stdout (`squeal --version | true`) is not a failure of the command.
            let _ = writeln!(stdout, "{VERSION}");
            0
        }
        _ => {
            let _ = writeln!(
                stderr,
                "squeal: this build answers only --version (spec 032)"
            );
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{VERSION, run};

    fn call(args: &[&str]) -> (u8, String, String) {
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&args, &mut out, &mut err);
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
        for args in [&[][..], &["status", "--json"][..], &["--help"][..]] {
            let (code, out, err) = call(args);
            assert_eq!((code, out.as_str()), (2, ""), "{args:?}");
            assert!(err.contains("--version"), "{err}");
        }
    }
}
