//! The snapshot's store sections that are neither the states' (row 032-13) nor presence (row
//! 032-12): `notes`, `daemonNotes`, the imports fields, the remote line and `listingFailed`,
//! `containers`, `runtimeFiles`, `unknownTestFiles`, and the `code` and `lint` blocks of
//! `src/core/status/snapshot.ts` (row 032-14). Each function returns the fields TypeScript spreads
//! into the snapshot, as a [`squeal_json::Object`] in TypeScript's property order; row 032-08
//! splices them. Values another row computes (the header, the daemon view, the policy) are
//! arguments of plain types defined here. Every function reads inside the caller's read
//! transaction of the main store ([`squeal_store::Snapshot`]); the code and lint stores are opened
//! read-only by path, never migrated (spec 032 D8). `test/contracts/status-sections/` holds the
//! golden cases and `README.md` there maps each section to its TypeScript function.

pub mod code;
pub mod daemon_notes;
pub mod imports;
pub mod inputs;
mod iso;
mod js_number;
pub mod keys;
pub mod lint;
mod not_run;
pub mod notes;
pub mod remote;
pub mod runtime;
pub mod unknown;
