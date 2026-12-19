//! `commandHelp`: use the same entries as top-level help, including all subcommands.
use crate::{HELP, Io};

pub(super) fn unknown(name: &str, io: &mut Io<'_>) -> u8 {
    let _ = write!(io.stderr, "squeal: unknown command \"{name}\"\n\n{HELP}");
    2
}

pub(super) fn command(name: &str, io: &mut Io<'_>) -> u8 {
    let command = match name {
        "reach" => "impact",
        "remote" => "pools",
        other => other,
    };
    let mut entry = false;
    let lines: Vec<_> = HELP
        .lines()
        .filter(|line| {
            if let Some(usage) = line.strip_prefix("  squeal ") {
                entry = usage.split_whitespace().next() == Some(command) && command != "<command>";
            } else if !line.starts_with("   ") {
                entry = false;
            }
            entry
        })
        .collect();
    if lines.is_empty() && !matches!(command, "remote-tunnel" | "store-process") {
        return unknown(name, io);
    }
    let _ = writeln!(io.stdout, "Usage:\n{}", lines.join("\n"));
    if command == "setup" {
        let _ = write!(io.stdout, "\n{}", include_str!("setup.txt"));
    }
    0
}
