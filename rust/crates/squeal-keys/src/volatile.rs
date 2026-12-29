//! The parts of a failure's first line that change between runs of the same
//! failure (`state/fingerprint.ts`, `VOLATILE`; spec 001 D6), and Node's
//! `stripVTControlCharacters`.
//!
//! The patterns are TypeScript's, spelled for Rust: JavaScript without the
//! `u` flag reads `\d`, `\w` and `\b` as ASCII and `/i` folds ASCII only, so
//! each is written as an explicit ASCII class; `\b` beside a word character
//! is a one-sided lookaround; `\s` is [`JS_SPACE`]. `fancy-regex` gives the
//! lookarounds, with JavaScript's leftmost-first backtracking order.

mod units;
#[cfg(test)]
mod vt_tests;

use fancy_regex::{Captures, Regex};
use squeal_json::JsString;
use std::sync::LazyLock;
pub(crate) use units::{pattern_text, restore};

/// JavaScript's `\s` as the inside of a character class (`js::is_js_whitespace`).
const JS_SPACE: &str = r"\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}";

fn pattern(text: &str) -> Regex {
    let text = text.replace("{S}", JS_SPACE).replace("{W}", "A-Za-z0-9_");
    Regex::new(&text).unwrap_or_else(|e| panic!("pattern {text}: {e}"))
}

/// The fixed rules, in order, with their `$n` replacements; the temp path rule goes between
/// the cache and UUID ones.
static BEFORE_TEMP: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    vec![
        (
            pattern(
                r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(?:\.[0-9]+)?(?:Z|[+-][0-9]{2}:?[0-9]{2})?",
            ),
            "<time>",
        ),
        (
            pattern(r"(?<![{W}])[0-9]+(?:\.[0-9]+)?[{S}]?ms(?![{W}])"),
            "<n>ms",
        ),
        (pattern(r"(?<![{W}])0[xX][0-9a-fA-F]+(?![{W}])"), "0x<addr>"),
        // An IPv4 address, `localhost`, a bracketed IPv6 address or a URL's host; never `path:line:col`.
        (
            pattern(
                r"(?<![{W}.-])((?:[0-9]{1,3}\.){3}[0-9]{1,3}|[lL][oO][cC][aA][lL][hH][oO][sS][tT]|\[[0-9a-fA-F:.]+\]|(?<=://)[{W}.-]+):[0-9]{1,5}(?![{W}])(?!:[0-9])",
            ),
            "${1}:<port>",
        ),
        (
            pattern(r"(?<![{W}])([pP][oO][rR][tT][{S}]+)[0-9]{1,5}(?![{W}])"),
            "${1}<port>",
        ),
        (
            pattern(r#"(?:[^{S}'"`(]*/)?node_modules/\.cache/[^{S}'"`):,]*"#),
            "<cache>",
        ),
    ]
});

static AFTER_TEMP: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    vec![
        (
            pattern(
                r"(?<![{W}])[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}(?![{W}])",
            ),
            "<uuid>",
        ),
        // At least one letter, so a long decimal value in an assertion is kept.
        (
            pattern(r"(?<![{W}])(?=[0-9a-fA-F]*[a-fA-F])[0-9a-fA-F]{16,}(?![{W}])"),
            "<hex>",
        ),
    ]
});

/// Squeal's scratch layout below a temp root, any worktree's key.
static SQUEAL_SCRATCH: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^squeal-[0-9]+/tmp/[^/]+(?=/)"));

/// A path the rules before task 011-14 masked: `<tmp>/tmp/<key>`.
static MASKED_SQUEAL_SCRATCH: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^<tmp>/tmp/(?:<hex>|[0-9]{16})(?=/)"));

/// Which Node's `stripVTControlCharacters` pattern (`lib/internal/util/inspect.js`, `ansi`) a
/// failure is read with. The pattern changed between Node 24.15 and 24.21, so the same message
/// can strip to different text, and so give a different fingerprint, summary and failure-text
/// id: `A\x1b[38:2:1:2:3mB` is `A:2:1:2:3mB` under the first and `AB` under the second. A store's
/// fingerprints are the ones its TypeScript daemon's Node wrote; there is no default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VtPattern {
    /// Node 22.19 to 24.15: an OSC sequence only as `ESC ]` with `;`-separated parameters and a
    /// terminator; `;` alone between numeric parameters.
    Node22,
    /// Node 24.21 and later (26.13): any OSC sequence up to its terminator, and `:` or `;`
    /// between numeric parameters (the colon form of a truecolour sequence).
    Node24_21,
}

/// Node 22.19 to 24.15's pattern, the JavaScript source spelled for Rust (`\d` as `[0-9]`).
static VT_NODE_22: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"[\x1B\x{9B}][\[\]()#;?]*",
        r"(?:(?:(?:(?:;[\-a-zA-Z0-9/#&.:=?%@~_]+)*",
        r"|[a-zA-Z0-9]+(?:;[\-a-zA-Z0-9/#&.:=?%@~_]*)*)?",
        r"(?:\x07|\x1B\\|\x{9C}))",
        r"|(?:(?:[0-9]{1,4}(?:;[0-9]{0,4})*)?",
        r"[0-9A-PR-TZcf-nq-uy=><~]))",
    ))
});

const VT_FALLBACK: &str = concat!(
    r"[\x1B\x{9B}][\[\]()#;?]*",
    r"(?:[0-9]{1,4}(?:[;:][0-9]{0,4})*)?",
    r"[0-9A-PR-TZcf-nq-uy=><~]",
);
static VT_WITHOUT_OSC: LazyLock<Regex> = LazyLock::new(|| pattern(VT_FALLBACK));

/// Node 24.21 and 26.13's pattern; `[\s\S]` is any character, so `(?s:.)`.
static VT_NODE_24_21: LazyLock<Regex> = LazyLock::new(|| {
    pattern(&format!(
        r"(?s:\x1B\].*?(?:\x07|\x1B\\|\x{{9C}}))|{VT_FALLBACK}"
    ))
});

/// `text` without terminal control sequences, as `vt`'s Node strips them.
pub fn strip_vt_control(text: &JsString, vt: VtPattern) -> JsString {
    restore(stripped_view(text, vt))
}

/// Still in pattern units for the subsequent split, trim and whitespace rules.
pub(crate) fn stripped_view(text: &JsString, vt: VtPattern) -> String {
    let view = pattern_text(text);
    if vt == VtPattern::Node22 {
        return VT_NODE_22.replace_all(&view, "").into_owned();
    }
    // For short messages the extra scans can cost more than the original match.
    if view.len() <= 128 {
        return VT_NODE_24_21.replace_all(&view, "").into_owned();
    }
    if !view.contains('\x1b') && !view.contains('\u{9b}') {
        return view.into_owned();
    }
    let Some((closed, tail)) = unterminated_osc_tail(&view) else {
        return VT_NODE_24_21.replace_all(&view, "").into_owned();
    };
    if closed.is_empty() {
        return VT_WITHOUT_OSC.replace_all(tail, "").into_owned();
    }
    let mut out = VT_NODE_24_21.replace_all(closed, "").into_owned();
    out.push_str(&VT_WITHOUT_OSC.replace_all(tail, ""));
    out
}

fn unterminated_osc_tail(view: &str) -> Option<(&str, &str)> {
    if !view.contains("\x1b]") {
        return None;
    }
    // Only the suffix after the last terminator can have an unterminated OSC.
    // Trying `.*?` at each ESC ] there would rescan the suffix quadratically.
    // No fallback match can cross BEL, ST or ESC \, so strip the halves separately.
    let split = view.char_indices().rev().find_map(|(i, c)| match c {
        '\x07' | '\u{9c}' => Some(i + c.len_utf8()),
        '\\' if view[..i].ends_with('\x1b') => Some(i + 1),
        _ => None,
    });
    let (closed, tail) = view.split_at(split.unwrap_or(0));
    tail.contains("\x1b]").then_some((closed, tail))
}

/// The temp roots a failure's paths are masked below, and the pattern that finds them.
#[derive(Debug)]
pub struct TempRoots {
    roots: Vec<String>,
    pattern: Regex,
}

impl TempRoots {
    /// `roots` as TypeScript reads them: `os.tmpdir()` without trailing slashes, its real
    /// path and `/tmp`. Repeats and empty ones are dropped; the longest comes first.
    pub fn new<S: AsRef<str>>(roots: &[S]) -> Self {
        let mut unique: Vec<String> = Vec::new();
        for root in roots {
            let root = units::encode(root.as_ref().encode_utf16());
            if !root.is_empty() && !unique.contains(&root) {
                unique.push(root);
            }
        }
        unique.sort_by_key(|r| std::cmp::Reverse(r.chars().count()));
        let spelled: Vec<String> = unique
            .iter()
            .map(|r| fancy_regex::escape(r).into())
            .collect();
        let pattern = pattern(&format!(
            r#"(?<![{{W}}.-])(?:<tmp>|{})(?:/[^{{S}}/'"`):,]+)+"#,
            spelled.join("|")
        ));
        Self {
            roots: unique,
            pattern,
        }
    }

    /// The path with the one segment below its deepest temp root read as `<tmp>`.
    fn mask(&self, path: &str) -> String {
        let Some(root) = self.deepest_root(path) else {
            return path.to_owned();
        };
        let rest = path.get(root.len() + 1..).unwrap_or("");
        let mut parts = vec!["<tmp>"];
        parts.extend(rest.split('/').skip(1));
        parts.join("/")
    }

    fn deepest_root(&self, path: &str) -> Option<String> {
        if path.starts_with("<tmp>/") {
            return first_match(&MASKED_SQUEAL_SCRATCH, path);
        }
        let mut deepest: Option<String> = None;
        for root in &self.roots {
            let Some(below) = path
                .strip_prefix(root.as_str())
                .and_then(|p| p.strip_prefix('/'))
            else {
                continue;
            };
            let held = match first_match(&SQUEAL_SCRATCH, below) {
                Some(scratch) => format!("{root}/{scratch}"),
                None => root.clone(),
            };
            if deepest.as_ref().is_none_or(|d| held.len() > d.len()) {
                deepest = Some(held);
            }
        }
        deepest
    }

    /// The fingerprint's normalized line (`normalize`): every rule in order.
    pub fn normalize(&self, line: &JsString) -> JsString {
        restore(self.normalize_view(&pattern_text(line)))
    }

    /// `renormalizeFingerprint`: normalize only the name and message, until stable.
    /// A masked scratch path can expose another such prefix on each pass.
    pub fn renormalize_fingerprint(&self, fingerprint: &JsString) -> JsString {
        let view = pattern_text(fingerprint);
        let Some(at) = view.rfind(" @ ") else {
            return fingerprint.clone();
        };
        let mut text = view[..at].to_owned();
        loop {
            let next = self.normalize_view(&text);
            if next == text {
                text.push_str(&view[at..]);
                return restore(text);
            }
            text = next;
        }
    }

    fn normalize_view(&self, line: &str) -> String {
        let mut text = line.to_owned();
        for (rule, replacement) in BEFORE_TEMP.iter() {
            text = rule.replace_all(&text, *replacement).into_owned();
        }
        text = self
            .pattern
            .replace_all(&text, |c: &Captures<'_, str>| self.mask(&c[0]))
            .into_owned();
        for (rule, replacement) in AFTER_TEMP.iter() {
            text = rule.replace_all(&text, *replacement).into_owned();
        }
        text
    }
}

fn first_match(rule: &Regex, text: &str) -> Option<String> {
    rule.find(text)
        .ok()
        .flatten()
        .map(|m| m.as_str().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Outputs of TypeScript's `describeFailure` with `TMPDIR` a symlink, `/tmp/sq-link-06`, to
    /// `/tmp/sq-real-06` (Node 26.13, 2026-12-11): the same three roots.
    #[test]
    fn masks_the_allocation_below_the_deepest_root() {
        let roots = TempRoots::new(&["/tmp/sq-link-06", "/tmp/sq-real-06", "/tmp", "/tmp", ""]);
        let cases = [
            ("at /tmp/vitest-AbC/sub/a.js:3", "at <tmp>/sub/a.js:3"),
            ("/tmp/squeal-1000/tmp/k1/x-AbC/a.js", "<tmp>/a.js"),
            ("/tmp/sq-real-06/x/a.js", "<tmp>/a.js"),
            ("/tmp/sq-link-06/squeal-7/tmp/kk/al/b.js", "<tmp>/b.js"),
            ("<tmp>/tmp/<hex>/x-1/a.js", "<tmp>/a.js"),
            ("<tmp>/other/a.js", "<tmp>/other/a.js"),
            ("src/tmp/a.js", "src/tmp/a.js"),
        ];
        for (line, normalized) in cases {
            assert_eq!(roots.normalize(&line.into()), normalized, "{line}");
        }
    }

    #[test]
    fn ports_only_after_a_host_or_the_word() {
        let roots = TempRoots::new(&["/tmp"]);
        assert_eq!(roots.normalize(&"src/a.ts:12:5".into()), "src/a.ts:12:5");
        assert_eq!(
            roots.normalize(&"http://api.local:8080/x".into()),
            "http://api.local:<port>/x"
        );
        assert_eq!(
            roots.normalize(&"[::1]:3000 PORT\u{FEFF}80".into()),
            "[::1]:<port> PORT\u{FEFF}<port>"
        );
        assert_eq!(roots.normalize(&"10.0.0.1:22:1".into()), "10.0.0.1:22:1");
    }

    #[test]
    fn ascii_word_boundaries_as_javascript_reads_them() {
        let roots = TempRoots::new(&["/tmp"]);
        // `é` is no word character in JavaScript's `\b`, so the hex after it is masked.
        assert_eq!(roots.normalize(&"é0123456789abcdef0".into()), "é<hex>");
        assert_eq!(
            roots.normalize(&"took 15\u{85}ms".into()),
            "took 15\u{85}ms"
        );
        assert_eq!(roots.normalize(&"took 1.5\u{3000}ms".into()), "took <n>ms");
    }

    /// `stripVTControlCharacters` of each input: the first column on Node 22.19 and 24.15, the
    /// second on Node 24.21 and 26.13 (2026-12-11, the same within each pair).
    #[test]
    fn strips_as_each_node_does() {
        let cases = [
            ("A\u{1b}[38:2:1:2:3mB", "A:2:1:2:3mB", "AB"),
            ("\u{1b}[31mred\u{1b}[39m \u{9b}1;2mx", "red x", "red x"),
            (
                "\u{1b}]8;;http://x\u{7}link\u{1b}]8;;\u{1b}\\",
                "link",
                "link",
            ),
            ("\u{1b}]0;title\u{7}t", "t", "t"),
            ("a\u{1b}]8;;http://x/a b\u{7}c", "attp://x/a b\u{7}c", "ac"),
            ("\u{1b}[1;31;4mX\u{1b}[0m", "X", "X"),
            ("\u{1b}]0;multi\nline\u{7}z", "ulti\nline\u{7}z", "z"),
        ];
        for (text, node22, node24_21) in cases {
            assert_eq!(
                strip_vt_control(&text.into(), VtPattern::Node22),
                node22,
                "{text:?}"
            );
            assert_eq!(
                strip_vt_control(&text.into(), VtPattern::Node24_21),
                node24_21,
                "{text:?}"
            );
        }
    }
}
