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

/// `Number(text)`: the workspace's one converter (`squeal_keys::js_number`, review wave-3 N1).
pub use squeal_keys::js_number::string_to_number;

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

/// `a <= b`, false when either is `NaN`: `!le(a, b)` is TypeScript's `!(a <= b)` branch.
pub fn le(a: f64, b: f64) -> bool {
    a <= b
}

/// `a < b`, false when either is `NaN`.
pub fn lt(a: f64, b: f64) -> bool {
    a < b
}

/// `Math.min(a, b)`: `NaN` when either is, and `-0` below `+0`.
pub fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == b {
        return if a.is_sign_negative() { a } else { b };
    }
    if a < b { a } else { b }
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
