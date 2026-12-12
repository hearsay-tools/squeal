//! `String.prototype.localeCompare` with no arguments, as Node's ICU answers it: the collation of
//! the default locale, tertiary strength, punctuation not ignored.

use std::cmp::Ordering;

use icu_collator::options::CollatorOptions;
use icu_collator::{Collator, CollatorBorrowed};
use icu_locale_core::Locale;

/// A collator for one locale.
pub struct Collation {
    collator: CollatorBorrowed<'static>,
}

impl Collation {
    /// The collation of `locale`, a BCP 47 tag; the root collation when it does not parse.
    pub fn new(locale: &str) -> Self {
        let locale: Locale = locale.parse().unwrap_or(Locale::UNKNOWN);
        let collator = Collator::try_new((&locale).into(), CollatorOptions::default())
            .or_else(|_| Collator::try_new(Default::default(), CollatorOptions::default()))
            .expect("the compiled data holds the root collation");
        Self { collator }
    }

    /// The collation of the default locale ICU reads from `env` ([`default_locale`]).
    pub fn from_env(env: impl Fn(&str) -> Option<String>) -> Self {
        Self::new(&default_locale(env))
    }

    /// `a.localeCompare(b)`'s sign.
    pub fn compare(&self, a: &str, b: &str) -> Ordering {
        self.collator.compare(a, b)
    }

    /// `a.localeCompare(b)`'s sign for JavaScript strings, as UTF-16 code units, lone surrogates
    /// included (review wave-3c B2).
    ///
    /// Node's ICU collates a lone surrogate as an unassigned code point of its own value: after
    /// U+D7FF, before the private use area U+E000 to U+F8FF, which collates the same way, and
    /// long before U+FFFD. ICU4X's own UTF-16 entry reads it as U+FFFD instead, so this one
    /// renames the lone surrogates the two strings hold, in their order, onto the first
    /// private-use code points, and moves each private-use character up by as many. The order
    /// is Node's but for a string holding one of the last private-use code points before
    /// U+F900 (as many as the distinct lone surrogates) beside a lone surrogate, which stays
    /// at U+F8FF.
    pub fn compare_utf16(&self, a: &[u16], b: &[u16]) -> Ordering {
        let lone = |units: &[u16]| -> Vec<u16> {
            char::decode_utf16(units.iter().copied())
                .filter_map(|c| c.err().map(|e| e.unpaired_surrogate()))
                .collect()
        };
        let mut lone_units = lone(a);
        lone_units.extend(lone(b));
        if lone_units.is_empty() {
            let text = |units: &[u16]| String::from_utf16_lossy(units);
            return self.collator.compare(&text(a), &text(b));
        }
        lone_units.sort_unstable();
        lone_units.dedup();
        let shift = u32::try_from(lone_units.len()).expect("at most 2,048 lone surrogates");
        let text = |units: &[u16]| -> String {
            char::decode_utf16(units.iter().copied())
                .map(|c| match c {
                    Ok(c) if (PRIVATE_USE..=LAST_PRIVATE_USE).contains(&u32::from(c)) => {
                        char::from_u32((u32::from(c) + shift).min(LAST_PRIVATE_USE))
                            .expect("a private-use code point")
                    }
                    Ok(c) => c,
                    Err(e) => {
                        let rank = lone_units
                            .binary_search(&e.unpaired_surrogate())
                            .expect("listed");
                        let rank = u32::try_from(rank).expect("below 2,048");
                        char::from_u32(PRIVATE_USE + rank).expect("a private-use code point")
                    }
                })
                .collect()
        };
        self.collator.compare(&text(a), &text(b))
    }
}

/// The private use area of the Basic Multilingual Plane, which collates as unassigned code
/// points do, right after the surrogates.
const PRIVATE_USE: u32 = 0xE000;
const LAST_PRIVATE_USE: u32 = 0xF8FF;

/// The default locale as ICU finds it on a POSIX system: the first of `LC_ALL`, `LC_MESSAGES`
/// and `LANG` that is set, even when it is empty, its encoding and modifier dropped
/// (`pl_PL.UTF-8` is `pl-PL`). A set but empty one is the root locale `und` and hides the
/// ones after it; `C`, `POSIX` or none set is `en-US`. Both collate as the root.
/// `LC_COLLATE`, `LC_CTYPE` and `LANGUAGE` are not read (Node 22.19 and 26.13, NOTES.md).
pub fn default_locale(env: impl Fn(&str) -> Option<String>) -> String {
    let Some(posix) = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| env(name))
    else {
        return "en-US".to_owned();
    };
    let name = posix.split(['.', '@']).next().unwrap_or_default();
    match name {
        "" => "und".to_owned(),
        "C" | "POSIX" => "en-US".to_owned(),
        name => name.replace('_', "-"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locale(vars: &[(&str, &str)]) -> String {
        default_locale(|name| {
            vars.iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| (*v).to_owned())
        })
    }

    #[test]
    fn reads_the_locale_as_icu_does() {
        assert_eq!(locale(&[]), "en-US");
        assert_eq!(locale(&[("LANG", "C.UTF-8")]), "en-US");
        assert_eq!(locale(&[("LANG", "pl_PL.UTF-8")]), "pl-PL");
        assert_eq!(locale(&[("LC_ALL", ""), ("LANG", "sv_SE.UTF-8")]), "und");
        assert_eq!(
            locale(&[("LC_MESSAGES", ""), ("LANG", "pl_PL.UTF-8")]),
            "und"
        );
        assert_eq!(
            locale(&[("LC_ALL", ""), ("LC_MESSAGES", "pl_PL.UTF-8")]),
            "und"
        );
        assert_eq!(locale(&[("LANG", "")]), "und");
        assert_eq!(locale(&[("LC_ALL", "pl_PL.UTF-8")]), "pl-PL");
        for c in ["C", "POSIX", "C.UTF-8"] {
            assert_eq!(locale(&[("LC_ALL", c), ("LANG", "pl_PL.UTF-8")]), "en-US");
        }
        assert_eq!(
            locale(&[("LC_COLLATE", "pl_PL.UTF-8"), ("LC_CTYPE", "pl_PL.UTF-8")]),
            "en-US"
        );
        assert_eq!(
            locale(&[("LC_ALL", "de_DE@euro"), ("LANG", "sv_SE")]),
            "de-DE"
        );
        assert_eq!(
            locale(&[("LC_MESSAGES", "cs_CZ.UTF-8"), ("LANG", "C")]),
            "cs-CZ"
        );
    }

    #[test]
    fn sorts_lone_surrogates_as_node_does() {
        // Node 26.13's `localeCompare` order of these strings (review wave-3c B2); the two
        // spellings of U+10000 tie.
        let node: [&[u16]; 24] = [
            &[97],
            &[97, 0xD800],
            &[98],
            &[120, 0xD800, 121],
            &[120, 0xDBFF, 97],
            &[120, 0xE001],
            &[0xD800, 0xDC00],
            &[0xD800, 0xDC00],
            &[0xF900],
            &[0xD7FF],
            &[0xD7FF, 98],
            &[0xD800],
            &[0xD800, 97],
            &[0xD800, 98],
            &[0xD800, 122],
            &[0xD800, 0xE000],
            &[0xD801, 97],
            &[0xDC00],
            &[0xDC00, 0xD800],
            &[0xE000],
            &[0xE000, 0xD800],
            &[0xF8FF],
            &[0xFFFD],
            &[0xFFFD, 97],
        ];
        let c = Collation::new("en-US");
        for (i, a) in node.iter().enumerate() {
            for (j, b) in node.iter().enumerate() {
                let want = if a == b { Ordering::Equal } else { i.cmp(&j) };
                assert_eq!(c.compare_utf16(a, b), want, "{a:x?} against {b:x?}");
            }
        }
        // The review's repro: ICU4X's own UTF-16 entry reads a lone surrogate as U+FFFD.
        let (z, a) = ([0xD800, 122], [0xFFFD, 97]);
        assert_eq!(c.compare_utf16(&z, &a), Ordering::Less);
        assert_eq!(c.collator.compare_utf16(&z, &a), Ordering::Greater);
    }

    #[test]
    fn sorts_by_the_locale_tailoring() {
        let words = ["ś", "ss", "s", "t"];
        let sorted = |locale: &str| {
            let c = Collation::new(locale);
            let mut w = words.to_vec();
            w.sort_by(|a, b| c.compare(a, b));
            w
        };
        assert_eq!(sorted("en-US"), ["s", "ś", "ss", "t"]);
        assert_eq!(sorted("pl-PL"), ["s", "ss", "ś", "t"]);
        assert_eq!(sorted("not a locale"), ["s", "ś", "ss", "t"]);
        assert_eq!(sorted("und"), ["s", "ś", "ss", "t"]);
    }
}
