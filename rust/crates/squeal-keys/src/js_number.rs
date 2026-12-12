//! `Number(text)` for a string (ECMA-262 `StringToNumber`): the one home of it in the workspace
//! (review wave-3 N1). It lives here beside [`crate::js`], whose JavaScript whitespace it trims
//! by, and which `squeal-ps`, `squeal-presence`, `squeal-sections` and later readers already
//! depend on; `squeal-json` depends on nothing and would need that whitespace class copied.

use crate::js::js_trim;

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
    // 2, 8 and 16 are the only radices `StringToNumber` accepts: each digit is whole bits.
    let width = radix.trailing_zeros();
    let mut bits = digits.chars().flat_map(|c| {
        let digit = c.to_digit(radix).unwrap_or(0);
        (0..width).rev().map(move |i| (digit >> i) & 1 == 1)
    });
    let bits: Vec<bool> = bits.by_ref().skip_while(|bit| !bit).collect();
    round_bits(&bits)
}

/// The integer whose binary digits are `bits` (most significant first, the first one set, or
/// none), rounded once to the nearest double, ties to even: the top 53 bits, then the guard bit
/// and the sticky bit of everything below it, as ECMAScript rounds a literal's exact value.
/// Past `f64::MAX` it is `Infinity`.
fn round_bits(bits: &[bool]) -> f64 {
    const SIGNIFICAND: usize = 53;
    let value = |bits: &[bool]| bits.iter().fold(0u64, |n, &bit| (n << 1) | u64::from(bit));
    if bits.len() <= SIGNIFICAND {
        return value(bits) as f64;
    }
    let mut significand = value(&bits[..SIGNIFICAND]);
    let guard = bits[SIGNIFICAND];
    let sticky = bits[SIGNIFICAND + 1..].iter().any(|&bit| bit);
    let mut exponent = bits.len() - SIGNIFICAND;
    if guard && (sticky || significand & 1 == 1) {
        significand += 1;
        if significand == 1 << SIGNIFICAND {
            significand >>= 1;
            exponent += 1;
        }
    }
    // The value is below 2^(exponent + 53); a double holds it while that is at most 2^1024.
    if exponent + SIGNIFICAND > 1024 {
        return f64::INFINITY;
    }
    // 2^exponent exactly, from its bits (exponent at most 971 here), then one exact product.
    significand as f64 * f64::from_bits(((exponent as u64) + 1023) << 52)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string_to_number_is_javascripts() {
        let cases: [(&str, f64); 10] = [
            ("", 0.0),
            (" 12 ", 12.0),
            ("1e3", 1000.0),
            ("0x10", 16.0),
            ("-Infinity", f64::NEG_INFINITY),
            ("\u{feff}7", 7.0),
            ("00012", 12.0),
            ("777\n", 777.0),
            ("-0", -0.0),
            ("1.5", 1.5),
        ];
        for (text, want) in cases {
            let got = string_to_number(text);
            assert_eq!(got.to_bits(), want.to_bits(), "{text:?}");
        }
        for text in ["abc", "1.2.3", "-0x10", ".", "\u{85}1", "1_0"] {
            assert!(string_to_number(text).is_nan(), "{text:?}");
        }
        assert_eq!(string_to_number(&"9".repeat(400)), f64::INFINITY);
    }

    #[test]
    fn radix_literals_round_once() {
        // Node 26.13: `Number(text)` of each, as IEEE-754 bits (review wave-3 B1).
        for (text, bits) in [
            (
                "0x100000000000008000000000000000001",
                0x47f0_0000_0000_0001_u64,
            ),
            ("0x100000000000008000000000000000000", 0x47f0_0000_0000_0000),
            ("0x100000000000018000000000000000000", 0x47f0_0000_0000_0002),
            ("0xffffffffffffffffffffffffffffffff", 0x47f0_0000_0000_0000),
            ("0x20000000000001", 0x4340_0000_0000_0000),
            ("0x20000000000003", 0x4340_0000_0000_0002),
            ("0x1fffffffffffff", 0x433f_ffff_ffff_ffff),
            ("0x0", 0),
            ("0x000", 0),
        ] {
            assert_eq!(string_to_number(text).to_bits(), bits, "{text}");
        }
        assert_eq!(
            string_to_number(&format!("0x{}", "f".repeat(256))),
            f64::INFINITY
        );
        assert_eq!(
            string_to_number(&format!("0xfffffffffffff8{}", "0".repeat(242))),
            f64::MAX
        );
        assert_eq!(
            string_to_number(&format!("0xfffffffffffff7{}", "f".repeat(242))),
            f64::MAX
        );
        assert_eq!(
            string_to_number(&format!("0x3{}", "f".repeat(32))),
            2f64.powi(130)
        );
    }

    #[test]
    fn presence_cases_are_javascripts() {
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
    fn sections_cases_are_javascripts() {
        assert_eq!(string_to_number("12"), 12.0);
        assert_eq!(string_to_number(" 12\n"), 12.0);
        assert_eq!(string_to_number(""), 0.0);
        assert_eq!(string_to_number("0x10"), 16.0);
        assert_eq!(string_to_number("1e3"), 1000.0);
        assert_eq!(string_to_number("-3"), -3.0);
        assert_eq!(string_to_number("2."), 2.0);
        assert!(string_to_number("inf").is_nan());
        assert!(string_to_number("1_0").is_nan());
        assert!(string_to_number("0x").is_nan());
        assert!(string_to_number("--1").is_nan());
        assert_eq!(string_to_number("-Infinity"), f64::NEG_INFINITY);
    }
}
