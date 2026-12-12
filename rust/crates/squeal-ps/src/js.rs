//! JavaScript's conversions and regular expressions the readers lean on.
//!
//! The patterns are TypeScript's, spelled for Rust as `squeal-keys`' `volatile.rs` spells them.
//! JavaScript without the `u` flag reads `\d` and `\w` as ASCII and `/i` folds ASCII only, so
//! each is an explicit class; `\s` is `{S}` (`squeal_keys::js::is_js_whitespace`); `.` matches
//! anything but a line terminator (`{DOT}`); with `m`, `^` and `$` sit beside a line terminator
//! (`\n`, `\r`, U+2028, U+2029) or at the ends (`{BOL}`, `{EOL}`); `\b` beside a word character
//! is a one-sided lookaround. `fancy-regex` matches leftmost-first, as a backtracking engine
//! does, so the captures are irregexp's. JavaScript matches UTF-16 code units and Rust matches
//! characters: every quantified class in these patterns ends at ASCII or whitespace, which no
//! surrogate half is, so a match never ends inside an astral character and both agree.

use fancy_regex::Regex;
use squeal_keys::js::js_trim;

const JS_SPACE: &str = r"\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}";
const TERMINATORS: &str = r"\n\r\x{2028}\x{2029}";

/// A TypeScript pattern spelled with the placeholders above.
pub fn pattern(text: &str) -> Regex {
    let text = text
        .replace("{BOL}", &format!("(?:\\A|(?<=[{TERMINATORS}]))"))
        .replace("{EOL}", &format!("(?=[{TERMINATORS}]|\\z)"))
        .replace("{DOT}", &format!("[^{TERMINATORS}]"))
        .replace("{S}", JS_SPACE)
        .replace("{W}", "A-Za-z0-9_");
    Regex::new(&text).unwrap_or_else(|e| panic!("pattern {text}: {e}"))
}

/// `Number(text)` for a string (ECMAScript `StringToNumber`): JavaScript whitespace trimmed, an
/// empty string `0`, `0x`, `0o` and `0b` literals without a sign, `Infinity` with an optional
/// sign, else a decimal literal; anything else `NaN`. (`squeal-presence` and `squeal-sections`
/// hold the same function; a shared home is a `squeal-keys` change, outside this row.)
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

/// `Number.isInteger`.
pub fn is_integer(x: f64) -> bool {
    x.is_finite() && x.trunc() == x
}

/// `Math.round`: the nearest integer, halves toward `+Infinity`; `-0` for `[-0.5, -0]`.
pub fn math_round(x: f64) -> f64 {
    if !x.is_finite() || x.trunc() == x {
        return x;
    }
    let floor = x.floor();
    let rounded = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if rounded == 0.0 && x < 0.0 {
        -0.0
    } else {
        rounded
    }
}

/// `Math.max(0, x)`: `NaN` stays `NaN`, `-0` gives `0`.
pub fn max_zero(x: f64) -> f64 {
    if x.is_nan() || x > 0.0 { x } else { 0.0 }
}

/// `String(n)`, as a path segment (`squeal_json::number`, which writes `NaN` and the infinities
/// as `String` does).
pub fn number_text(n: f64) -> String {
    squeal_json::number(n)
}

/// `path.posix.basename(path)`: after the last `/`, trailing slashes dropped; `""` for `/`.
pub fn basename(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(at) => &trimmed[at + 1..],
        None => trimmed,
    }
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
    fn math_round_is_javascripts() {
        for (x, want) in [
            (0.5_f64, 1.0_f64),
            (1.5, 2.0),
            (2.5, 3.0),
            (-0.5, -0.0),
            (-1.5, -1.0),
            (-2.5, -2.0),
            (-0.4, -0.0),
            (0.49999999999999994, 0.0),
            (4503599627370495.5, 4503599627370496.0),
            (-0.0, -0.0),
        ] {
            assert_eq!(math_round(x).to_bits(), want.to_bits(), "{x}");
        }
        assert!(math_round(f64::NAN).is_nan());
    }

    #[test]
    fn basename_is_nodes() {
        for (path, want) in [
            ("", ""),
            ("/", ""),
            ("//", ""),
            ("a", "a"),
            ("/usr/bin/node", "node"),
            ("a//", "a"),
            ("/a/b/", "b"),
            ("./odd", "odd"),
        ] {
            assert_eq!(basename(path), want, "{path:?}");
        }
    }

    #[test]
    fn number_text_is_string_of_a_number() {
        assert_eq!(number_text(1e21), "1e+21");
        assert_eq!(number_text(-0.0), "0");
        assert_eq!(number_text(f64::INFINITY), "Infinity");
        assert_eq!(number_text(349493.0), "349493");
    }
}
