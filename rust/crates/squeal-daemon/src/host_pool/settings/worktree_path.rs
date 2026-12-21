//! A `core.worktree` value resolved against the common dir as it streams in, in bounded memory:
//! `normalize(common_dir.join(value))` with one pair of quotes removed, as TypeScript's
//! `resolve(commonDir, value.replace(/^"(.*)"$/, "$1"))`. The value itself may be any length.
//!
//! Only a path of at most [`BOUND`] bytes is kept. Components past it are counted, not kept: a
//! `..` pops a counted one first, so a long value that pops back to a short path resolves
//! exactly. A path still past the bound is `None`: no system call takes a path that long
//! (Linux `PATH_MAX` is 4096 with its NUL, macOS 1024), so TypeScript's `gitDirIs` of it is false
//! too and both go on to the next candidate.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

/// The longest path kept, in bytes.
pub const BOUND: usize = 4096;

/// A path built one value character at a time.
#[derive(Clone)]
struct Resolver {
    /// The kept path, `/`-separated, empty for the root.
    path: Vec<u8>,
    /// Where each kept component starts in `path` (its `/`).
    starts: Vec<usize>,
    /// Components past the bound, above the kept ones.
    deep: usize,
    /// The component being read; `None` once it is past the bound.
    part: Option<Vec<u8>>,
    started: bool,
}

impl Resolver {
    fn new(base: &Path) -> Self {
        let mut r = Self {
            path: Vec::new(),
            starts: Vec::new(),
            deep: 0,
            part: Some(Vec::new()),
            started: false,
        };
        r.base(base);
        r
    }

    fn base(&mut self, base: &Path) {
        for component in base.components() {
            match component {
                Component::Normal(name) => self.push(name.as_bytes()),
                Component::ParentDir => self.pop(),
                _ => {}
            }
        }
    }

    /// The value's next character; a leading `/` makes it absolute.
    fn char(&mut self, c: char) {
        if !self.started && c == '/' {
            *self = Self::new(Path::new("/"));
        }
        self.started = true;
        if c == '/' {
            self.end_part();
        } else {
            self.extend(c.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }

    /// Whitespace inside the value: part of the current component (`None`: past the bound).
    fn run(&mut self, run: Option<&[u8]>) {
        self.started = true;
        match run {
            Some(bytes) => self.extend(bytes),
            None => self.part = None,
        }
    }

    fn extend(&mut self, bytes: &[u8]) {
        if let Some(part) = &mut self.part {
            if part.len() + bytes.len() > BOUND {
                self.part = None;
            } else {
                part.extend_from_slice(bytes);
            }
        }
    }

    fn end_part(&mut self) {
        match self.part.replace(Vec::new()) {
            None => self.deep += 1,
            Some(part) => match part.as_slice() {
                b"" | b"." => {}
                b".." => self.pop(),
                name => self.push(name),
            },
        }
    }

    fn push(&mut self, name: &[u8]) {
        if self.deep > 0 || self.path.len() + 1 + name.len() > BOUND {
            self.deep += 1;
        } else {
            self.starts.push(self.path.len());
            self.path.push(b'/');
            self.path.extend_from_slice(name);
        }
    }

    /// `..`: the root stays the root.
    fn pop(&mut self) {
        if self.deep > 0 {
            self.deep -= 1;
        } else if let Some(start) = self.starts.pop() {
            self.path.truncate(start);
        }
    }

    fn finish(mut self) -> Option<PathBuf> {
        self.end_part();
        if self.deep > 0 {
            return None;
        }
        let path = if self.path.is_empty() {
            b"/"
        } else {
            &self.path[..]
        };
        Some(PathBuf::from(OsStr::from_bytes(path)))
    }
}

/// A whitespace run since the value's last character: inside the value if one follows.
#[derive(Default)]
struct Run {
    any: bool,
    /// Its bytes; `None` once past the bound (the component it joins is past it too).
    bytes: Option<Vec<u8>>,
    /// `\r`, U+2028 or U+2029: `.` takes none, so inside the value they mean no match.
    terminator: bool,
}

/// One `core.worktree` value after `=` and its leading whitespace: the characters the regex
/// keeps, `"..."` resolved without its quotes.
pub struct Value {
    /// The value as written.
    plain: Resolver,
    /// After a leading `"`: the value one character behind, for when it also ends with `"`.
    inner: Option<Resolver>,
    held: Option<char>,
    chars: usize,
    run: Run,
    terminator: bool,
}

impl Value {
    pub fn new(common_dir: &Path) -> Self {
        Self {
            plain: Resolver::new(common_dir),
            inner: None,
            held: None,
            chars: 0,
            run: Run::default(),
            terminator: false,
        }
    }

    /// A whitespace character: trailing, unless a later character makes it inner.
    pub fn space(&mut self, c: char) {
        let run = &mut self.run;
        if !run.any {
            *run = Run {
                any: true,
                bytes: Some(Vec::new()),
                terminator: false,
            };
        }
        run.terminator |= matches!(c, '\r' | '\u{2028}' | '\u{2029}');
        if let Some(bytes) = &mut run.bytes {
            if bytes.len() + c.len_utf8() > BOUND {
                run.bytes = None;
            } else {
                bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
            }
        }
    }

    /// A character that is not whitespace.
    pub fn char(&mut self, c: char) {
        let run = std::mem::take(&mut self.run);
        if self.chars == 0 && c == '"' {
            self.inner = Some(self.plain.clone());
        }
        if run.any {
            self.terminator |= run.terminator;
            self.plain.run(run.bytes.as_deref());
        }
        self.plain.char(c);
        if let Some(inner) = self.inner.as_mut().filter(|_| self.chars > 0) {
            // The first character is the opening quote; the one held is inside from the second.
            if let Some(held) = self.held.filter(|_| self.chars > 1) {
                inner.char(held);
            }
            if run.any {
                inner.run(run.bytes.as_deref());
            }
        }
        self.held = Some(c);
        self.chars += 1;
    }

    /// At the line's end: `None` when the regex does not match (a line terminator inside),
    /// else the candidate, `None` inside when it is past [`BOUND`].
    pub fn finish(self) -> Option<Option<PathBuf>> {
        if self.terminator {
            return None;
        }
        Some(match self.inner {
            Some(inner) if self.chars >= 2 && self.held == Some('"') => inner.finish(),
            _ => self.plain.finish(),
        })
    }
}
