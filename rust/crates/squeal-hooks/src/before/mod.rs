//! Pre-tool decisions over trusted, borrowed facts. See NOTES.md for the two write boundaries.
mod command;
mod files;

pub use command::{Command, Context, Jest, NodeProject, Project, Python, recognize};
pub use files::{Listing, Matching, Ordinary, resolve};
