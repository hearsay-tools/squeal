//! The `ps` snapshot (spec 014 D1, D4, D7, D8; spec 032 Wave 3c, row 032-23): `snapshot.ts`,
//! `snapshot-shape.ts`, `snapshot-unknown.ts`, `flags.ts`, `flags-files.ts` and
//! `flags-processes.ts` over the model, and the JSON `squeal ps --json` prints.

mod flags;
mod flags_duplicates;
mod flags_files;
mod flags_life;
mod flags_processes;
pub mod installed;
pub mod json;
mod json_daemon;
pub mod machines;
pub mod model;
pub mod shape;
mod shape_daemons;
mod shape_of;
pub mod units;
mod unknown;
pub mod window;

pub use window::{ContainerLister, SAMPLE_MS, SnapshotOptions, take_snapshot};
