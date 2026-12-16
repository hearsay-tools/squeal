//! Native tree-sitter complexity counting, `code.sqlite` pass, CRAP scoring, and bounded
//! `listing-pathspecs` run-evidence listing checks (spec 032 Wave 9b, rows 032-284 and 032-285).
//!
//! Writers target scratch/test stores only before Wave 12 cutover (spec 032 Non-goals).
//!
//! Serialize one worktree's rounds. Use two short `writer::snapshot` reads so
//! policy matching, cursor and manifest decoding never run under SQLite:
//! 1. Read [`pass::Pass::read`] or [`crap::Step::read`]. Release the transaction.
//! 2. Call [`pass::Pass::plan`] or [`crap::Cursor::plan`], then read the plan
//!    inside a second snapshot. Release that transaction before `compute`.
//! 3. Keep the owned batch in an `Arc`. For a small round use `apply` in one
//!    writer job. For bounded staging, commit `stage(tx, i)` for each index
//!    in `0..stages()` in order, then `publish(tx)` as a final job. Use this
//!    staged route when a policy switch must survive a later failed judgment.
//! 4. Replay only a job known not to have committed. On successful publication,
//!    [`pass::Pass::ack`] advances complexity bookkeeping. Coverage has no
//!    in-memory cursor: run a new step on coverage arrivals at any revision.

pub mod count;
pub mod crap;
pub mod listings;
pub mod pass;
pub mod store;
