//! Python static import graph via `tree-sitter-python` (row 032-282).
mod parse;
pub use parse::{ImportKind, ParsedPython, PythonImport, parse_python};
