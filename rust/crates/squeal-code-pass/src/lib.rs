//! Native tree-sitter complexity counting, `code.sqlite` pass, CRAP scoring, and bounded
//! `listing-pathspecs` run-evidence listing checks (spec 032 Wave 9b, rows 032-284 and 032-285).
//!
//! Writers target scratch/test stores only before Wave 12 cutover (spec 032 Non-goals).

pub mod count;
pub mod crap;
pub mod listings;
pub mod pass;
pub mod store;
