//! The text helpers every status renderer uses, ported from TypeScript (spec 032, row 032-17):
//! `src/core/text.ts` ([`words`]), `src/core/state/check-name.ts` ([`check`]),
//! `src/core/state/slow-text.ts` ([`slow`]), `src/core/state/group-text.ts` ([`group`]) and
//! `src/core/retry/text.ts` ([`retry`]), with the clock texts in an injected [`zone::Zone`].
//!
//! Inputs are typed views ([`views`], [`retry_views`]) decoded from the snapshot's
//! `squeal_json` values: a field of the wrong type fails the decode, once, at the edge. Text is
//! a `JsString` end to end and numbers are `f64`, as JavaScript holds them. `NOTES.md` maps
//! each TypeScript function to its port and its golden cases.

pub mod js;

pub mod check;
pub mod daemon;
pub mod decode;
pub mod detail;
pub mod group;
pub mod posix;
pub mod retry;
pub mod retry_views;
pub mod slow;
pub mod views;
pub mod words;
pub mod work;
pub mod zone;
