//! The three traps a port of the keys falls into (spec 032 D4), each found by
//! experiment (`research/frozen-store-and-keys.md` 2): JavaScript orders
//! strings by UTF-16 code units, its `\s` is not Unicode's `White_Space`, and
//! Node's stat times are `sec * 1000 + nsec / 1e6` in f64. Also the UTF-16
//! lengths and slices JavaScript's `length` and `slice` read.

use std::cmp::Ordering;

/// JavaScript's `a < b` order: UTF-16 code units, not UTF-8 bytes (`fs/compare.ts`).
///
/// The two differ when an astral character (a surrogate, U+D800 to U+DFFF)
/// meets one from U+E000 to U+FFFF: UTF-16 puts the astral one first.
pub fn compare_utf16(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `values` sorted as JavaScript's `.sort()` and `.sort(compare)` sort strings: stable, by
/// [`compare_utf16`].
pub fn sort_utf16<S: AsRef<str>>(values: &mut [S]) {
    values.sort_by(|a, b| compare_utf16(a.as_ref(), b.as_ref()));
}

/// `values` without repeats, then sorted by [`compare_utf16`]: `[...new Set(values)].sort()`.
pub fn sorted_unique<S: AsRef<str>>(values: impl IntoIterator<Item = S>) -> Vec<String> {
    let mut out: Vec<String> = values.into_iter().map(|v| v.as_ref().to_owned()).collect();
    sort_utf16(&mut out);
    out.dedup();
    out
}

/// Whether JavaScript's `\s` matches `c`: ECMAScript's WhiteSpace and LineTerminator.
///
/// U+FEFF is one, U+0085 is not: the reverse of Unicode's `White_Space`, which
/// Rust's `char::is_whitespace` and the `regex` crate's `\s` follow.
pub fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// `text.replace(/\s+/g, "")`.
pub fn strip_js_whitespace(text: &str) -> String {
    text.chars().filter(|&c| !is_js_whitespace(c)).collect()
}

/// `text.trim()`: JavaScript's whitespace off both ends.
pub fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_whitespace)
}

/// `text.trim().replace(/\s+/g, " ")`.
pub fn collapse_js_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut gap = false;
    for c in js_trim(text).chars() {
        if is_js_whitespace(c) {
            gap = true;
            continue;
        }
        if gap {
            out.push(' ');
            gap = false;
        }
        out.push(c);
    }
    out
}

/// Node's stat time in milliseconds, `sec * 1000 + nsec / 1e6` in f64
/// (`msFromTimeSpec`, `lib/internal/fs/utils.js`): what `file_hashes.mtime_ms`
/// and `ctime_ms` hold. `(sec * 1e9 + nsec) / 1e6` rounds differently.
pub fn stat_ms(sec: i64, nsec: i64) -> f64 {
    // An i64 above 2^53 rounds, as the JavaScript number Node reads it into does.
    #[allow(clippy::cast_precision_loss)]
    let (sec, nsec) = (sec as f64, nsec as f64);
    sec * 1000.0 + nsec / 1e6
}

/// `text.length`: UTF-16 code units.
pub fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `text.slice(from, to)` with offsets in UTF-16 code units, clamped to the
/// text. A cut inside a surrogate pair leaves a lone surrogate in JavaScript;
/// here it is U+FFFD, as Node's UTF-8 encoder writes one, so a hash agrees.
pub fn utf16_slice(text: &str, from: usize, to: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let to = to.min(units.len());
    let from = from.min(to);
    String::from_utf16_lossy(&units[from..to])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_order_puts_astral_before_private_use_and_fullwidth() {
        let (astral, private, fullwidth) = ("\u{1F600}", "\u{E000}", "\u{FF5E}");
        assert_eq!(compare_utf16(astral, private), Ordering::Less);
        assert_eq!(compare_utf16(astral, fullwidth), Ordering::Less);
        // UTF-8 bytes, Rust's own `str` order, say the reverse.
        assert!(astral > private && astral > fullwidth);
        let mut names = vec![fullwidth, private, astral, "a", ""];
        sort_utf16(&mut names);
        assert_eq!(names, ["", "a", astral, private, fullwidth]);
    }

    #[test]
    fn javascript_whitespace_has_bom_and_not_next_line() {
        assert!(is_js_whitespace('\u{FEFF}'));
        assert!(!is_js_whitespace('\u{85}'));
        // Unicode's White_Space is the reverse.
        assert!(!'\u{FEFF}'.is_whitespace() && '\u{85}'.is_whitespace());
        for c in ['\u{A0}', '\u{2028}', '\u{3000}', '\u{0B}', '\u{200A}'] {
            assert!(is_js_whitespace(c), "{c:?}");
        }
        assert!(!is_js_whitespace('\u{180E}') && !is_js_whitespace('\u{200B}'));
        assert_eq!(strip_js_whitespace("\u{FEFF}a \u{85}b\t"), "a\u{85}b");
        assert_eq!(
            collapse_js_whitespace("  a \u{FEFF}\t b\u{85}  "),
            "a b\u{85}"
        );
    }

    #[test]
    fn stat_ms_is_node_formula_in_f64() {
        assert_eq!(stat_ms(1_700_000_000, 123_456_789), 1_700_000_000_123.456_8);
        assert_eq!(stat_ms(1_765_432_109, 999_999_999), 1_765_432_110_000.0);
        // The total in nanoseconds over 1e6 rounds the other way here (Node gives the same pair).
        let total = (4_102_444_800_i64 * 1_000_000_000 + 500_000_001) as f64 / 1e6;
        assert_eq!(stat_ms(4_102_444_800, 500_000_001), 4_102_444_800_500.0);
        assert_eq!(total, 4_102_444_800_500.000_5);
        assert_eq!(stat_ms(0, 0), 0.0);
    }

    #[test]
    fn slices_by_utf16_units() {
        let text = "x\u{1F600} f";
        assert_eq!(utf16_len(text), 5);
        assert_eq!(utf16_slice(text, 3, 99), " f");
        assert_eq!(utf16_slice(text, 2, 3), "\u{FFFD}");
        assert_eq!(utf16_slice(text, 4, 2), "");
    }
}
