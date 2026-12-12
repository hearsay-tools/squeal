//! The work lines of text `status` (spec 032, row 032-19): what is in progress and what to do
//! next, ported from `src/core/status/` (`outstanding-text.ts`, `next-step.ts`,
//! `next-step-text.ts`, `tier-text.ts`, `holds.ts`, `feed-late.ts`, `slot-holders.ts`,
//! `focused.ts`, `test-frame.ts`, `phase-files.ts`) and `noResultsText`
//! (`src/core/delivery/header.ts`).
//!
//! Each renderer reads a [`views::WorkSnapshot`] decoded once from the snapshot's value, and
//! prints local clock times through an injected [`crate::zone::Zone`]. `NOTES.md`, "Work
//! lines", maps each TypeScript branch to its golden case in `test/contracts/status-work/`.

pub mod feed_late;
pub mod focused;
pub mod focused_views;
pub mod header;
pub mod holds;
pub mod next_step;
pub mod next_step_text;
pub mod next_step_tier;
pub mod outstanding;
pub mod outstanding_retry;
pub mod phase_files;
pub mod slot_holders;
pub mod standing;
pub mod test_frame;
pub mod tier_text;
pub mod tier_views;
pub mod views;
