//! JS/TS static import graph via `oxc_parser` and `oxc_resolver` (row 032-281).
mod parse;
pub use parse::{ParsedModule, ParsedSpecifier, SpecifierKind, parse_module};
