//! Static JS/TS (`oxc_parser`, `oxc_resolver`) and Python (`tree-sitter-python`) import graphs,
//! plus barrel detection for `squeal impact` (spec 032 Wave 9a).

pub mod barrel;
pub mod js;
pub mod python;
