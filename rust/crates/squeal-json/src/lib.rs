//! JSON output byte-identical to `JSON.stringify` (spec 032 D9).
//!
//! A Wave 0 stub (spec 032 row 032-01); row 032-05 fills it.

/// The crate's name, so the stub has one item to test.
pub const CRATE: &str = "squeal-json";

#[cfg(test)]
mod tests {
    #[test]
    fn names_itself() {
        assert_eq!(super::CRATE, "squeal-json");
    }
}
