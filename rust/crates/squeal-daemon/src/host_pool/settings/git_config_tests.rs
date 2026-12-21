//! The streaming scan against `squeal_store::layout::core_worktree_named` over the whole text,
//! at every read size, and its limits: Node's largest file, a read error after a match, and a
//! path past any system call.

use super::worktree_path::BOUND;
use super::*;
use squeal_store::layout::core_worktree_named;
use std::io;

const COMMON: &str = "/r/.git/modules/m";

/// Hands out `text` in pieces of `step` bytes, then `tail` (an error, or the end).
struct Pieces<'a> {
    text: &'a [u8],
    step: usize,
    tail: Option<io::ErrorKind>,
}

impl Read for Pieces<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.text.is_empty() {
            return match self.tail.take() {
                Some(kind) => Err(kind.into()),
                None => Ok(0),
            };
        }
        let n = self.step.min(out.len()).min(self.text.len());
        out[..n].copy_from_slice(&self.text[..n]);
        self.text = &self.text[n..];
        Ok(n)
    }
}

fn scan_with(text: &[u8], step: usize, max: u64) -> Option<PathBuf> {
    let pieces = Pieces {
        text,
        step,
        tail: None,
    };
    scan(Path::new(COMMON), pieces, max)
}

fn whole(text: &[u8]) -> Option<PathBuf> {
    core_worktree_named(Path::new(COMMON), &String::from_utf8_lossy(text))
}

/// Pieces a config is made of: both regexes' tokens, JavaScript whitespace, line terminators,
/// quotes, path steps and broken UTF-8.
const ATOMS: &[&[u8]] = &[
    b"\n",
    b"\r",
    b" ",
    b"\t",
    b"[",
    b"]",
    b"\"",
    b"=",
    b"/",
    b".",
    b"..",
    b"a",
    b"core",
    b"CoRe",
    b"cores",
    b"user",
    b"worktree",
    b"WorkTree",
    b"worktre",
    b"\xC2\xA0",
    b"\xEF\xBB\xBF",
    b"\xE2\x80\xA8",
    b"\xC2\x85",
    b"\xE2\x80",
    b"\xFF",
    b"\xF0\x9F\x98\x80",
    b"\xF0\x9F",
    b"\xC4\xB0",
    b"\xE2\x84\xAA",
];

/// A config biased toward `[core]` and `worktree =` lines.
fn config(seed: &mut u64) -> Vec<u8> {
    let mut next = || {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed
    };
    let mut out = Vec::new();
    for _ in 0..next() % 6 {
        match next() % 4 {
            0 => out.extend_from_slice(b"[core]\n"),
            1 => out.extend_from_slice(b"\tworktree = "),
            _ => {}
        }
        for _ in 0..next() % 12 {
            out.extend_from_slice(ATOMS[(next() % ATOMS.len() as u64) as usize]);
        }
        if next() % 3 > 0 {
            out.push(b'\n');
        }
    }
    out
}

#[test]
fn matches_the_whole_text_parser_at_every_read_size() {
    let mut seed = 0x9E37_79B9_7F4A_7C15;
    let mut matched = 0;
    for _ in 0..20_000 {
        let text = config(&mut seed);
        let want = whole(&text);
        matched += usize::from(want.is_some());
        for step in [1, 2, 3, 5, CHUNK] {
            assert_eq!(
                scan_with(&text, step, NODE_MAX),
                want,
                "{:?} by {step}",
                String::from_utf8_lossy(&text)
            );
        }
    }
    assert!(matched > 1_000, "the corpus reaches a match ({matched})");
}

#[test]
fn keeps_the_store_cases() {
    for text in [
        "[core]\n\tworktree = ../../../m\n",
        "[CORE]\nWorkTree=\"/x/y/\"\n",
        "[core \"sub\"]\nworktree = a\r\n",
        "[user]\nworktree = a\n",
        "[core]\nworktree =   \n",
        "[core]\nworktree = \"\"\n",
        "[core]\nworktree = a\nworktree = b\n",
        "[core]\n[]\nworktree = a",
        "[user]\n[\"x\"]\nworktree = a",
        "\u{FEFF}[core]\n\u{A0}worktree\u{A0}=\u{A0}a\u{A0}",
        "[core]\n\u{85}worktree = a",
        "[core]\nworktree = a\rb\n",
        "[core]\nworktree = a\u{2028}b\n",
        "[core]\nworktree = \" a  b \"\n",
        "[core]\nworktree = \"\n",
        "[core]\nworktree = \"/abs\"\n",
        "[core]\nworktree = \"x\" y\"\n",
        "[core]\nworktree = /../..//./x/\n",
    ] {
        for step in [1, 4, CHUNK] {
            assert_eq!(
                scan_with(text.as_bytes(), step, NODE_MAX),
                whole(text.as_bytes()),
                "{text:?}"
            );
        }
    }
}

#[test]
fn the_file_is_read_whole_before_a_match_counts() {
    let text = b"[core]\nworktree = a\n";
    let failing = |tail| Pieces {
        text,
        step: 3,
        tail: Some(tail),
    };
    assert_eq!(
        scan(Path::new(COMMON), failing(io::ErrorKind::Other), NODE_MAX),
        None
    );
    // An interrupted read is retried, as Node retries `EINTR`.
    assert_eq!(
        scan(
            Path::new(COMMON),
            failing(io::ErrorKind::Interrupted),
            NODE_MAX
        ),
        Some(PathBuf::from("/r/.git/modules/m/a"))
    );
}

#[test]
fn past_nodes_largest_file_it_is_unread() {
    let found = Some(PathBuf::from("/r/.git/modules/m/a"));
    let ascii = b"[core]\nworktree = a\n";
    assert_eq!(scan_with(ascii, 7, 20), found);
    assert_eq!(scan_with(ascii, 7, 19), None, "one byte past");
    // Bytes, not what they decode to: U+20AC is 3 bytes, U+1F600 4, then a bad byte and a
    // character cut short.
    let mixed = [&ascii[..], "\u{20AC}\u{1F600}".as_bytes(), b"\xFF\xE2\x82"].concat();
    assert_eq!(scan_with(&mixed, 1, 30), found);
    assert_eq!(scan_with(&mixed, 1, 29), None);
    // A match early, the limit late: still unread, as `readFileSync` throws first.
    let long = [&ascii[..], &[b'#'; 3 * CHUNK]].concat();
    assert_eq!(scan_with(&long, CHUNK, 3 * CHUNK as u64), None);
    assert_eq!(scan_with(&long, CHUNK, 3 * CHUNK as u64 + 20), found);
    assert_eq!(
        NODE_MAX,
        (1 << 29) - 24 - 1,
        "V8's longest string, less one"
    );
}

#[test]
fn a_long_value_resolves_exactly_while_its_path_fits() {
    let scan_text = |text: &str| scan_with(text.as_bytes(), CHUNK, NODE_MAX);
    // Exactly `BOUND` bytes, and one past.
    let fill = |n: usize| "x".repeat(n);
    let base = "/r/.git/modules/m/";
    let at_bound = format!("[core]\nworktree = {}\n", fill(BOUND - base.len()));
    assert_eq!(scan_text(&at_bound).unwrap().as_os_str().len(), BOUND);
    let past = format!("[core]\nworktree = {}\n", fill(BOUND + 1 - base.len()));
    assert_eq!(scan_text(&past), None);
    // Deep, then popped back: the path, however long the value.
    let deep = format!(
        "[core]\nworktree = {}{}k\n",
        "dd/".repeat(5000),
        "../".repeat(5000)
    );
    assert_eq!(scan_text(&deep), Some(PathBuf::from("/r/.git/modules/m/k")));
    let popped = format!("[core]\nworktree = {}/../k\n", fill(3 * BOUND));
    assert_eq!(
        scan_text(&popped),
        Some(PathBuf::from("/r/.git/modules/m/k"))
    );
    let spaced = format!("[core]\nworktree = \"a{}b/..\"  \n", " ".repeat(3 * BOUND));
    assert_eq!(scan_text(&spaced), Some(PathBuf::from("/r/.git/modules/m")));
    // A path past the bound is the first match: a later line does not replace it.
    assert_eq!(scan_text(&format!("{past}worktree = k\n")), None);
    // Above the root, `..` stays at the root.
    let up = format!("[core]\nworktree = {}k\n", "../".repeat(9000));
    assert_eq!(scan_text(&up), Some(PathBuf::from("/k")));
}
