//! The parts of a failure's first line that change between runs of the same
//! failure (`state/fingerprint.ts`, `VOLATILE`; spec 001 D6), and Node's
//! `stripVTControlCharacters`.
//!
//! The patterns are TypeScript's, spelled for Rust: JavaScript without the
//! `u` flag reads `\d`, `\w` and `\b` as ASCII and `/i` folds ASCII only, so
//! each is written as an explicit ASCII class; `\b` beside a word character
//! is a one-sided lookaround; `\s` is [`JS_SPACE`]. `fancy-regex` gives the
//! lookarounds, with JavaScript's leftmost-first backtracking order.

use fancy_regex::{Captures, Regex};
use std::sync::LazyLock;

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

/// Node 26's `stripVTControlCharacters` (`lib/internal/util/inspect.js`). Node 22 and
/// 24.15 have an older pattern; this one is the pinned development Node's (`.node-version`).
static VT_CONTROL: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?s:\x1B\].*?(?:\x07|\x1B\\|\x{9C}))|[\x1B\x{9B}][\[\]()#;?]*(?:[0-9]{1,4}(?:[;:][0-9]{0,4})*)?[0-9A-PR-TZcf-nq-uy=><~]",
    )
});

/// `text` without terminal control sequences.
pub fn strip_vt_control(text: &str) -> String {
    VT_CONTROL.replace_all(text, "").into_owned()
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
            let root = root.as_ref();
            if !root.is_empty() && !unique.iter().any(|r| r == root) {
                unique.push(root.to_owned());
            }
        }
        unique.sort_by_key(|r| std::cmp::Reverse(r.encode_utf16().count()));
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
    pub fn normalize(&self, line: &str) -> String {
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
            assert_eq!(roots.normalize(line), normalized, "{line}");
        }
    }

    #[test]
    fn ports_only_after_a_host_or_the_word() {
        let roots = TempRoots::new(&["/tmp"]);
        assert_eq!(roots.normalize("src/a.ts:12:5"), "src/a.ts:12:5");
        assert_eq!(
            roots.normalize("http://api.local:8080/x"),
            "http://api.local:<port>/x"
        );
        assert_eq!(
            roots.normalize("[::1]:3000 PORT\u{FEFF}80"),
            "[::1]:<port> PORT\u{FEFF}<port>"
        );
        assert_eq!(roots.normalize("10.0.0.1:22:1"), "10.0.0.1:22:1");
    }

    #[test]
    fn ascii_word_boundaries_as_javascript_reads_them() {
        let roots = TempRoots::new(&["/tmp"]);
        // `é` is no word character in JavaScript's `\b`, so the hex after it is masked.
        assert_eq!(roots.normalize("é0123456789abcdef0"), "é<hex>");
        assert_eq!(roots.normalize("took 15\u{85}ms"), "took 15\u{85}ms");
        assert_eq!(roots.normalize("took 1.5\u{3000}ms"), "took <n>ms");
    }

    #[test]
    fn strips_colour_and_hyperlinks() {
        assert_eq!(
            strip_vt_control("\u{1b}[31mred\u{1b}[39m \u{9b}1;2mx"),
            "red x"
        );
        assert_eq!(
            strip_vt_control("\u{1b}]8;;http://x\u{7}link\u{1b}]8;;\u{1b}\\"),
            "link"
        );
    }
}
