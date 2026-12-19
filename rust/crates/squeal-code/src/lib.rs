//! `squeal code` (spec 032 D10, Slice 1a): the report TypeScript's `readCodeReport`
//! reads from `code.sqlite` and `store.sqlite` (`src/cli/code-report.ts`), its JSON
//! ([`report_json`]) and its text ([`format_code_report`]), byte for byte.
//!
//! [`store`] reads the code store's rows, [`since`] and [`told`] whose changes and views a report
//! is of, [`coverage`] its coverage part. TypeScript sorts its lists with ICU `localeCompare`;
//! [`Collation`] does the same with ICU4X (`NOTES.md`).

pub mod collate;
pub mod coverage;
mod json;
mod named;
pub mod report;
pub mod since;
pub mod store;
mod text;
pub mod told;
pub mod words;

pub use collate::Collation;
pub use json::report_json;
pub use report::{CodeReport, ReportOptions, read_code_report};
pub use store::CodeReads;
pub use text::format_code_report;

/// JavaScript's `<` on strings: UTF-16 code-unit order.
pub fn utf16_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}
