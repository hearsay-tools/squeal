//! The service harness captures pipes; live drivers use deadline-bound files.
//! They speak the same squeal-dev command and JSON reply protocol.
use squeal_json::Value;
use std::{path::Path, process::Command};

pub const BIN: &str = env!("CARGO_BIN_EXE_squeal-dev");

pub fn command(root: &Path, op: &str) -> Command {
    let mut cmd = Command::new(BIN);
    cmd.env_clear().arg(op).arg(root);
    cmd
}

#[track_caller]
pub fn client(
    root: &Path,
    op: &str,
    args: &[&str],
    input: &str,
    run: impl FnOnce(&mut Command, &str) -> (i32, String),
) -> (i32, Value) {
    let (exit, out) = run(command(root, op).args(args), input);
    let reply = squeal_json::parse(&out).unwrap();
    assert_eq!(
        exit == 0,
        reply.get("error").is_none(),
        "{op} {args:?}: {out}"
    );
    (exit, reply)
}
