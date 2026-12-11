//! JavaScript's conversions the presence readers lean on.

use squeal_keys::js::js_trim;

/// `Number(text)` for a string (ECMAScript `StringToNumber`): JavaScript whitespace trimmed, an
/// empty string `0`, `0x`, `0o` and `0b` literals without a sign, `Infinity` with an optional
/// sign, else a decimal literal; anything else `NaN`.
pub fn string_to_number(text: &str) -> f64 {
    let text = js_trim(text);
    if text.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(digits) = text.strip_prefix(prefix) {
            return radix_number(digits, radix);
        }
    }
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    if unsigned == "Infinity" {
        return if text.starts_with('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    if !is_decimal_literal(unsigned) {
        return f64::NAN;
    }
    text.parse().unwrap_or(f64::NAN)
}

/// Digits, an optional fraction (`1.`, `.5`, `1.5`) and an optional exponent.
fn is_decimal_literal(text: &str) -> bool {
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(at) => (&text[..at], Some(&text[at + 1..])),
        None => (text, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !digits(fraction) || whole.len() + fraction.len() == 0 {
        return false;
    }
    match exponent {
        None => true,
        Some(e) => {
            let e = e.strip_prefix(['+', '-']).unwrap_or(e);
            !e.is_empty() && digits(e)
        }
    }
}

fn radix_number(digits: &str, radix: u32) -> f64 {
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return f64::NAN;
    }
    match u128::from_str_radix(digits, radix) {
        // `u128 as f64` rounds to nearest, as the literal's value is rounded.
        Ok(n) => n as f64,
        Err(_) => digits.chars().fold(0.0, |acc, c| {
            acc * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
        }),
    }
}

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
    fn string_to_number_is_javascripts() {
        let cases: [(&str, f64); 16] = [
            ("", 0.0),
            (" \n", 0.0),
            (" 12 ", 12.0),
            ("1e3", 1000.0),
            ("1.", 1.0),
            (".5", 0.5),
            ("+5", 5.0),
            ("-5", -5.0),
            ("0x10", 16.0),
            ("0b101", 5.0),
            ("0o17", 15.0),
            ("-Infinity", f64::NEG_INFINITY),
            ("\u{feff}7", 7.0),
            ("1E+2", 100.0),
            ("00012", 12.0),
            ("1.5e-1", 0.15),
        ];
        for (text, want) in cases {
            assert_eq!(string_to_number(text), want, "{text:?}");
        }
        for text in [
            "abc", "12abc", "-0x10", "inf", "NaN", "infinity", "1_000", ".", "e5", "1e", "0x",
            "\u{85}1",
        ] {
            assert!(string_to_number(text).is_nan(), "{text:?}");
        }
    }

    #[test]
    fn int32_and_wraps_as_javascript() {
        assert_eq!(int32_and(4.0, 4), 4);
        assert_eq!(int32_and(4_294_967_300.0, 4), 4);
        assert_eq!(int32_and(f64::NAN, 4), 0);
        assert_eq!(int32_and(-4.0, 4), 4);
    }
}
