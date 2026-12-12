//! JavaScript's conversions the presence readers lean on.

/// `Number(text)`: the workspace's one converter (`squeal_keys::js_number`, review wave-3 N1).
pub use squeal_keys::js_number::string_to_number;

/// `ToInt32(x) & mask`, as `Number(field) & mask` reads a flag.
pub fn int32_and(x: f64, mask: i32) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    let wrapped = x.trunc().rem_euclid(4_294_967_296.0) as u32;
    (wrapped as i32) & mask
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn int32_and_wraps_as_javascript() {
        assert_eq!(int32_and(4.0, 4), 4);
        assert_eq!(int32_and(4_294_967_300.0, 4), 4);
        assert_eq!(int32_and(f64::NAN, 4), 0);
        assert_eq!(int32_and(-4.0, 4), 4);
    }
}
