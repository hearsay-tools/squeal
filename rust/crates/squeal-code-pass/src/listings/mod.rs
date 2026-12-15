//! Bounded `listing-pathspecs` keeper checks (`src/core/run-evidence/listings.ts`, row 032-27).

mod names;
pub use names::*;

use std::collections::HashSet;

/// Unique directories in observation order. The root listing `./` asks Git for `.`.
pub fn listing_directories<'a>(listings: &[&'a str]) -> Vec<&'a str> {
    let mut seen = HashSet::new();
    listings
        .iter()
        .map(|listing| match listing.strip_suffix('/') {
            None | Some("") => ".",
            Some(dir) => dir,
        })
        .filter(|dir| seen.insert(*dir))
        .collect()
}

/// Arguments following the `ls-files` options, empty for the whole-tree fallback.
pub fn listing_pathspecs<'a>(directories: &[&'a str]) -> Vec<&'a str> {
    if fits_pathspecs(directories) {
        std::iter::once("--")
            .chain(directories.iter().copied())
            .collect()
    } else {
        Vec::new()
    }
}
