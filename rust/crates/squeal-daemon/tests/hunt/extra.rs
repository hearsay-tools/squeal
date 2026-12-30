//! The place for a reviewer's own steps. Empty on `main`. Example:
//!
//! ```ignore
//! fn link(h: &mut Hunt, at: usize, _: &mut Random) -> String {
//!     let to = h.root(at).join(world::LISTED).join("e9");
//!     let _ = std::os::unix::fs::symlink("e0", to);
//!     "e9 is a link".into()
//! }
//! pub const STEPS: &[Step] = &[Step { name: "link", weight: 6, run: link }];
//! ```
use super::steps::Step;

pub const STEPS: &[Step] = &[];
