//! The detail and configuration lines of text `status` (spec 032, row 032-21), ported from
//! `src/core/status/*.ts` and `state/header.ts`: the counts of the `Known failures:` and
//! `Affected checks:` lines ([`checks`]), the revision and worktree lines ([`identity`]), the
//! full-suite checkpoint ([`full_suite`]), the remote, unlisted and container lines ([`remote`]),
//! imports ([`imports`]), shared results ([`shared`]), the commit line ([`commit`]), code,
//! coverage and lint ([`code`], [`lint`]), configuration ([`config`]), and the `--full` block's
//! own block ([`block`], with [`unknown_files`] and [`runtime`]).
//!
//! Each renderer reads a narrow view decoded once from the snapshot value (the fields it
//! reads, with their JavaScript types); `NOTES.md`, "Detail lines", maps each TypeScript
//! function to its port and its golden cases (`test/contracts/status-detail/`).

pub mod block;
pub mod checks;
pub mod code;
pub mod commit;
pub mod config;
pub mod full_suite;
pub mod identity;
pub mod imports;
pub mod lint;
pub mod remote;
pub mod runtime;
pub mod shared;
pub mod unknown_files;

use squeal_json::JsString;

/// `s.startsWith(prefix)`, by code unit.
pub(crate) fn starts_with(s: &JsString, prefix: &str) -> bool {
    let prefix: Vec<u16> = prefix.encode_utf16().collect();
    s.len_utf16() >= prefix.len() && s.units().take(prefix.len()).eq(prefix.iter().copied())
}

/// `s.endsWith(suffix)`, by code unit.
pub(crate) fn ends_with(s: &JsString, suffix: &JsString) -> bool {
    let (len, n) = (s.len_utf16(), suffix.len_utf16());
    len >= n && s.units().skip(len - n).eq(suffix.units())
}

/// `s.slice(from)` for `from` within the string.
pub(crate) fn slice_from(s: &JsString, from: usize) -> JsString {
    s.slice(from, s.len_utf16())
}

/// `a`, `a and b`, `a, b and c`: `words.length < 2 ? (words[0] ?? "") : ...`.
pub(crate) fn and_text(words: &[JsString]) -> JsString {
    match words.split_last() {
        None => JsString::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => crate::js![crate::js::join(rest, ", "), " and ", last],
    }
}
