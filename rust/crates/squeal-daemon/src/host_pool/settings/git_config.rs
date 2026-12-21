//! `coreWorktree(commonDir)` over a config of any size in bounded memory (row 032-402).
//! TypeScript reads `<common>/config` whole with `readFileSync(…, "utf8")`, splits it on `\n`
//! and takes the first nonempty `/^\s*worktree\s*=\s*(.*?)\s*$/i` inside a `[core]` section
//! (`/^\s*\[\s*([^\]\s"]+)/`). This reads it in [`CHUNK`]-byte pieces, decodes them as
//! `String::from_utf8_lossy` would decode the whole file, and runs both regexes one character
//! at a time; the value resolves as it streams ([`worktree_path`]). The line rules are
//! `squeal_store::layout::core_worktree_named`'s, which the unit tests compare against.
//!
//! Like `readFileSync`, the whole file is read before any answer: a read error, or a file past
//! [`NODE_MAX`] bytes, is no candidate, even after a match. Bytes are bounded, time is not: a
//! stalled file system stalls this read as it stalls TypeScript's.

#[path = "worktree_path.rs"]
mod worktree_path;

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use rustix::fs::{Mode, OFlags, open};
use squeal_keys::js::is_js_whitespace;

use worktree_path::Value;

/// The read size: the scan's only buffer beside one value's bounded path.
pub const CHUNK: usize = 64 * 1024;

/// The largest file `readFileSync(path, "utf8")` returns. From 536,870,888 bytes
/// (`buffer.constants.MAX_STRING_LENGTH`) it throws `ERR_STRING_TOO_LONG`, by bytes whatever
/// they decode to: ASCII, 3-byte characters (a third as many UTF-16 units) and invalid bytes
/// alike, measured on Node 22.19.0 and 26.13.0. TypeScript's `coreWorktree` then has no text.
pub const NODE_MAX: u64 = 536_870_887;

/// The first `core.worktree` in the common dir's `config`, resolved against `common_dir`.
/// `None` when the file is missing, not a regular file (read nonblocking: a FIFO does not
/// block), unreadable or past [`NODE_MAX`] bytes, names none, or names a path past any system call.
pub fn core_worktree(common_dir: &Path) -> Option<PathBuf> {
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let file = File::from(open(common_dir.join("config"), flags, Mode::empty()).ok()?);
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    scan(common_dir, file, NODE_MAX)
}

/// [`core_worktree`] over any reader of at most `max` bytes.
pub fn scan(common_dir: &Path, mut input: impl Read, max: u64) -> Option<PathBuf> {
    let mut lines = Lines::new(common_dir);
    let mut buf = vec![0; CHUNK];
    let (mut kept, mut bytes) = (0, 0u64);
    loop {
        let n = match input.read(&mut buf[kept..]) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return None,
        };
        bytes += n as u64;
        let end = kept + n;
        let mut at = 0;
        while at < end {
            let (valid, bad) = match std::str::from_utf8(&buf[at..end]) {
                Ok(text) => (text, Some(0)),
                Err(e) => (
                    std::str::from_utf8(&buf[at..at + e.valid_up_to()]).unwrap_or_default(),
                    e.error_len(),
                ),
            };
            lines.text(valid);
            at += valid.len();
            match bad {
                Some(0) => {}
                Some(len) => {
                    lines.text("\u{FFFD}");
                    at += len;
                }
                // An incomplete character at the read's end: kept for the next read.
                None => break,
            }
        }
        buf.copy_within(at..end, 0);
        kept = end - at;
        if bytes > max {
            return None;
        }
    }
    if kept > 0 {
        // Cut short at the end of the file: one U+FFFD, as a lossy decode of the whole file.
        lines.text("\u{FFFD}");
    }
    lines.finish()
}

/// Where the line's characters are, against both regexes.
enum State {
    /// `^\s*`.
    Lead,
    /// After `[`: `\s*`, then the section name, kept to five characters.
    Header(String),
    /// `worktree`, this many letters matched.
    Key(usize),
    /// `\s*=` after the key.
    Equals,
    /// `\s*` after `=`.
    ValueLead,
    Value(Value),
    /// Nothing more on this line can match.
    Rest,
}

struct Lines<'a> {
    common_dir: &'a Path,
    core: bool,
    state: State,
    /// The first match's candidate (`Some(None)`: a path past any system call).
    found: Option<Option<PathBuf>>,
}

impl<'a> Lines<'a> {
    fn new(common_dir: &'a Path) -> Self {
        Self {
            common_dir,
            core: false,
            state: State::Lead,
            found: None,
        }
    }

    /// Decoded text: a line that can no longer match is skipped to its `\n`.
    fn text(&mut self, text: &str) {
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            if self.found.is_some() {
                return;
            }
            if matches!(self.state, State::Rest) {
                let Some(newline) = rest.find('\n') else {
                    return;
                };
                self.end_line();
                rest = &rest[newline + 1..];
                continue;
            }
            self.char(c);
            rest = &rest[c.len_utf8()..];
        }
    }

    fn char(&mut self, c: char) {
        if c == '\n' {
            return self.end_line();
        }
        let space = is_js_whitespace(c);
        self.state = match std::mem::replace(&mut self.state, State::Rest) {
            State::Lead if space => State::Lead,
            State::Lead if c == '[' => State::Header(String::new()),
            State::Lead | State::Key(_) if !self.core => State::Rest,
            State::Lead => self.key(0, c),
            State::Header(name) if name.is_empty() && space => State::Header(name),
            State::Header(name) if c == ']' || c == '"' || space => {
                self.section(&name);
                State::Rest
            }
            State::Header(mut name) => {
                if name.chars().count() < 5 {
                    name.push(c);
                }
                State::Header(name)
            }
            State::Key(8) | State::Equals if space => State::Equals,
            State::Key(8) | State::Equals if c == '=' => State::ValueLead,
            State::Key(n) if n < 8 => self.key(n, c),
            State::ValueLead if space => State::ValueLead,
            State::ValueLead => self.value(Value::new(self.common_dir), c, space),
            State::Value(value) => self.value(value, c, space),
            State::Key(_) | State::Equals | State::Rest => State::Rest,
        };
    }

    fn key(&self, n: usize, c: char) -> State {
        let letter = b"worktree"[n];
        if c.is_ascii() && (c as u8).eq_ignore_ascii_case(&letter) {
            State::Key(n + 1)
        } else {
            State::Rest
        }
    }

    /// A section header ends at its name: `[core]` or another section from here on. Without
    /// a name the line is no header, and the section before it goes on.
    fn section(&mut self, name: &str) {
        if !name.is_empty() {
            self.core = name.to_lowercase() == "core";
        }
    }

    fn value(&self, mut value: Value, c: char, space: bool) -> State {
        if space {
            value.space(c);
        } else {
            value.char(c);
        }
        State::Value(value)
    }

    fn end_line(&mut self) {
        match std::mem::replace(&mut self.state, State::Lead) {
            State::Header(name) => self.section(&name),
            State::Value(value) => self.found = value.finish(),
            _ => {}
        }
    }

    fn finish(mut self) -> Option<PathBuf> {
        self.end_line();
        self.found.flatten()
    }
}

#[cfg(test)]
#[path = "git_config_tests.rs"]
mod tests;
