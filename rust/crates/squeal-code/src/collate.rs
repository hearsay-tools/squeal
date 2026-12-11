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
}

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
