//! Native lint core, `lint.sqlite` schema v1 store, surface formatting, native `oxlint` provider,
//! ESLint Node worker-host bridge, and lint pass orchestration (spec 032 Wave 9b, rows 032-286
//! and 032-287).
//!
//! Writers target scratch/test stores only before Wave 12 cutover (spec 032 Non-goals).

pub mod core;
pub mod pass;
pub mod provider;
pub mod store;
pub mod surface;
