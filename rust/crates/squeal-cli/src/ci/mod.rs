//! `squeal ci` (`src/cli/ci*.ts`, rows 032-289, 032-290, 032-24..26).

use crate::Io;

pub(crate) fn run(_args: &[String], io: &mut Io<'_>) -> u8 {
    crate::unsupported(io.stderr)
}
