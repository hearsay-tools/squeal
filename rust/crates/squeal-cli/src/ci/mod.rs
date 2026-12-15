//! `squeal ci`: the subcommands inherit the process environment, including
//! the test clock. `record` also inherits stdio and relaunches this binary.
use crate::Io;
use squeal_ci::{
    endpoints::{ENDPOINTS_CHILD, serve_end},
    export, proof, publish, record, select,
};

pub(crate) fn run(args: &[String], io: &mut Io<'_>) -> u8 {
    let (sub, rest) = args
        .split_first()
        .map_or((None, args), |(s, r)| (Some(s.as_str()), r));
    let (code, out, err) = match sub {
        Some("record") => record::run_cli(rest, &io.cwd),
        Some("export") => export::run_cli(rest, &io.cwd),
        Some("publish") => publish::run_cli(rest, &io.cwd),
        Some("proof") => proof::run_cli(rest, &io.cwd),
        Some("select") => select::run_cli(rest, &io.cwd),
        Some(ENDPOINTS_CHILD) => {
            let code = serve_end();
            if code != 0 {
                let _ = writeln!(
                    io.stderr,
                    "squeal ci: {ENDPOINTS_CHILD} runs only when ci record starts it"
                );
            }
            return code as u8;
        }
        _ => {
            let why = sub.map_or_else(
                || "no subcommand".to_owned(),
                |name| format!("unknown \"{name}\""),
            );
            let _ = write!(
                io.stderr,
                "squeal ci: {why}\n{}{}{}{}{}",
                record::RECORD_USAGE,
                export::EXPORT_USAGE,
                publish::PUBLISH_USAGE,
                proof::PROOF_USAGE,
                select::SELECT_USAGE
            );
            return 2;
        }
    };
    let _ = io.stdout.write_all(out.as_bytes());
    let _ = io.stderr.write_all(err.as_bytes());
    // `record` has already converted signal deaths to 128 + signal.
    code as u8
}
