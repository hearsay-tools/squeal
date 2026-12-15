//! `squeal checks` (`src/cli/checks*.ts`, rows 032-288, 032-56, 032-256).

use crate::Io;

pub(crate) fn run(_args: &[String], io: &mut Io<'_>) -> u8 {
    crate::unsupported(io.stderr)
}
