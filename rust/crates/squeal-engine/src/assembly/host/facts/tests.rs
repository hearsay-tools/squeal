//! Each table against the branch that asks the same today, run as it stands.
//! A branch that asks the table itself (`native`, `own_node`, `wake_globs`, the
//! runner's name and its lane) would only be compared with itself, so its test
//! holds the answers it gave before.
mod adapters;
pub(in crate::assembly::host) mod bed;
mod cases;
mod configured;
mod demand;
mod home;
mod listed;
mod remote;
mod repeats;
mod retained;
mod runs;
