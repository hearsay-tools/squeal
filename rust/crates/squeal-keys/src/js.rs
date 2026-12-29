//! The three traps a port of the keys falls into (spec 032 D4), each found by
//! experiment (`research/frozen-store-and-keys.md` 2): JavaScript orders
//! strings by UTF-16 code units, its `\s` is not Unicode's `White_Space`, and
//! Node's stat times are `sec * 1000 + nsec / 1e6` in f64. JavaScript's
//! `length` and `slice`, which count UTF-16 code units, are `squeal_json::JsString`'s.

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
    if values.len() < 2 {
        return;
    }
    // ASCII bytes are their UTF-16 code units. Check once per string rather than
    // decoding the common path prefixes in every comparison. Keep the stable
    // sort for generic elements that carry distinct data beside equal strings.
    if values.iter().all(|value| value.as_ref().is_ascii()) {
        values.sort_by(|a, b| a.as_ref().cmp(b.as_ref()));
    } else {
        sort_unicode(values);
    }
}

// Keep the Unicode sort's inlining budget independent of the ASCII dispatch.
#[inline(never)]
fn sort_unicode<S: AsRef<str>>(values: &mut [S]) {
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
    fn sorts_stably_for_ascii_and_mixed_unicode() {
        #[derive(Clone, Debug, PartialEq, Eq)]
        struct Entry(&'static str, usize);
        impl AsRef<str> for Entry {
            fn as_ref(&self) -> &str {
                self.0
            }
        }
        for alphabet in [
            vec!["", "a", "a/b", "a\0", "z", "\u{7f}"],
            vec![
                "",
                "a",
                "é",
                "中",
                "\u{10000}",
                "😀",
                "\u{E000}",
                "\u{FFFF}",
            ],
        ] {
            // More than the small-sort cutoff, with distinct identities for equal strings.
            let mut values: Vec<_> = (0..128)
                .map(|i| Entry(alphabet[(i * 13 + i / 7) % alphabet.len()], i))
                .collect();
            let mut expected = values.clone();
            expected.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
            sort_utf16(&mut values);
            assert_eq!(values, expected);
        }
    }

    #[test]
    fn sort_matches_utf16_for_arbitrary_scalar_strings() {
        let mut values = vec!["src/a".to_owned(); 64];
        let edges = [
            0, 0x7f, 0x80, 0x7ff, 0x800, 0xd7ff, 0xe000, 0xffff, 0x10000, 0x10ffff,
        ];
        let mut state = 0x1234_5678_u32;
        for i in 0..1024 {
            let mut path = String::from("src/");
            for unit in 0..4 {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let scalar = if unit == 0 && i < edges.len() {
                    edges[i]
                } else {
                    state % 0x11_0000
                };
                path.push(char::from_u32(scalar).unwrap_or('a'));
            }
            values.push(path);
        }
        let mut expected = values.clone();
        expected.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        sort_utf16(&mut values);
        assert_eq!(values, expected);
    }

    #[test]
    fn tiny_slices_and_sorted_unique_keep_their_contents() {
        let mut empty: [&str; 0] = [];
        sort_utf16(&mut empty);
        for value in ["", "a", "😀", "\u{E000}"] {
            let mut one = [value];
            sort_utf16(&mut one);
            assert_eq!(one, [value]);
        }
        assert!(sorted_unique(empty).is_empty());
        assert_eq!(sorted_unique(["a", "", "a", "b", ""]), ["", "a", "b"]);
        assert_eq!(
            sorted_unique(["\u{E000}", "😀", "a", "😀", "\u{10000}", "\u{E000}"]),
            ["a", "\u{10000}", "😀", "\u{E000}"]
        );
        // A non-ASCII value after a large ASCII prefix must still select UTF-16 order.
        let mut late = vec!["a"; 100];
        late.extend(["\u{E000}", "😀"]);
        sort_utf16(&mut late);
        assert_eq!(&late[100..], ["😀", "\u{E000}"]);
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
}
