//! Byte sequences and hashes of every key, with no I/O (spec 032 D4).
//!
//! A Wave 0 stub (spec 032 row 032-01); row 032-06 fills it.

/// The crate's name, so the stub has one item to test.
pub const CRATE: &str = "squeal-keys";

#[cfg(test)]
mod tests {
    #[test]
    fn names_itself() {
        assert_eq!(super::CRATE, "squeal-keys");
    }
}
