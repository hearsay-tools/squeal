//! The runner-host client's worktree (021 D10, 032 D14).

mod entries;
mod git;
mod index;

pub use entries::{TreeEntry, TreeMode};
pub use git::{Answer, NoAnswer};

use squeal_json::JsString;
use squeal_keys::js::sorted_unique;
use std::collections::HashSet;
use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::time::Duration;

fn inside_root(path: &str) -> bool {
    !path.contains('\0')
        && path.split('/').next() != Some(".git")
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

/// Literal git argv, or `None` for a whole-tree listing. As in Node, lone
/// surrogates count as U+FFFD on argv, but can never name a member below.
pub fn tree_pathspecs(paths: &[JsString]) -> Option<Vec<String>> {
    const PREFIX: &str = ":(literal)";
    let mut seen = HashSet::new();
    let mut specs = Vec::new();
    let mut bytes = 0;
    for path in paths {
        let text = path.to_string_lossy();
        if !inside_root(&text) || !seen.insert(path) {
            continue;
        }
        bytes += PREFIX.len() + text.len() + 1;
        if seen.len() > 256 || bytes > 16 * 1024 {
            return None;
        }
        specs.push(format!("{PREFIX}{text}"));
    }
    Some(specs)
}

/// Match git's raw names exactly, once each, in request order. Never let a
/// non-UTF-8 name select the ignored file spelled with a replacement character.
pub fn tree_members<'a>(paths: &[JsString], names: impl Iterator<Item = &'a [u8]>) -> Vec<String> {
    let mut listed: HashSet<_> = names.collect();
    paths
        .iter()
        .filter_map(JsString::as_str)
        .filter(|path| inside_root(path) && listed.remove(path.as_bytes()))
        .map(str::to_owned)
        .collect()
}

/// Inputs for one worktree. Paths are absolute, `env` replaces rather than
/// extends the process environment, and `timeout` applies per git invocation.
pub struct Tree<'a> {
    pub root: &'a Path,
    pub git: &'a Path,
    pub env: &'a [(OsString, OsString)],
    pub temp_dir: &'a Path,
    pub timeout: Duration,
}

const LIST: &[&str] = &[
    "ls-files",
    "-z",
    "--cached",
    "--others",
    "--exclude-standard",
];

impl Tree<'_> {
    fn list(&self, specs: Option<&[String]>) -> io::Result<Vec<u8>> {
        let mut args = LIST.to_vec();
        if let Some(specs) = specs {
            if specs.is_empty() {
                return Ok(Vec::new());
            }
            args.push("--");
            args.extend(specs.iter().map(String::as_str));
        }
        self.run(&args, &[])
    }

    /// Tracked and untracked non-ignored names, once each, in JS sort order.
    pub fn tree_paths(&self) -> io::Result<Vec<String>> {
        let out = self.list(None)?;
        Ok(sorted_unique(
            out.split(|&b| b == 0)
                .filter_map(|name| str::from_utf8(name).ok())
                .filter(|path| inside_root(path)),
        ))
    }

    /// Membership uses the same bytes whether git lists a subset or the whole tree.
    pub fn tree_paths_for(&self, paths: &[JsString]) -> io::Result<Vec<String>> {
        let out = self.list(tree_pathspecs(paths).as_deref())?;
        Ok(tree_members(paths, out.split(|&b| b == 0)))
    }
}

impl Tree<'_> {
    /// NUL-delimited cached and non-ignored untracked names. Unlike the JS
    /// tree request, native reconciliation must keep non-Unicode names too.
    /// `moving`: without the folders that go away meanwhile (`NoAnswer`).
    pub fn raw_paths(&self, moving: bool) -> io::Result<Answer> {
        self.observe_moving(LIST, &[], moving)
    }

    /// One status supplies HEAD (including unborn), conflicts, ignored paths
    /// and nested checkouts. Never open an optional index lock or count commits.
    pub fn raw_status(&self, moving: bool) -> io::Result<Answer> {
        self.observe_moving(
            &[
                "status",
                "--porcelain=v2",
                "--branch",
                "--no-ahead-behind",
                "-z",
                "--untracked-files=all",
                "--ignored=matching",
                "--no-renames",
                "--ignore-submodules=all",
            ],
            &[],
            moving,
        )
    }

    /// Raw NUL-separated paths absent from the cached + untracked listing.
    /// `--no-index` is safe only after that membership check. Exit 1 is empty.
    pub fn raw_ignored(&self, input: &[u8]) -> io::Result<Vec<u8>> {
        if input.is_empty() {
            return Ok(Vec::new());
        }
        self.observe(&["check-ignore", "--no-index", "-z", "--stdin"], input)
    }

    /// Reads can include tracked files. Unlike `raw_ignored`, consult the index.
    pub fn ignored_reads(&self, input: &[u8]) -> io::Result<Vec<u8>> {
        if input.is_empty() {
            return Ok(Vec::new());
        }
        self.observe(&["check-ignore", "-z", "--stdin"], input)
    }

    /// Which of these folders one of the newest branches, tags or other refs has.
    pub fn on_a_tip<'a>(&self, folders: &[&'a str]) -> io::Result<HashSet<&'a str>> {
        const TIPS: &str = "--count=1000";
        let list = ["for-each-ref", "--sort=-committerdate", TIPS];
        let tips = self.observe(&[&list[..], &["--format=%(objectname)"]].concat(), &[])?;
        let tips = String::from_utf8_lossy(&tips);
        let tips: HashSet<_> = tips.lines().collect();
        let asked: Vec<_> = (tips.iter())
            .flat_map(|tip| folders.iter().map(move |&folder| (tip, folder)))
            .collect();
        if asked.is_empty() {
            return Ok(HashSet::new());
        }
        let input: String = (asked.iter())
            .map(|(tip, folder)| format!("{tip}:{folder}\n"))
            .collect();
        let verb = ["cat-file", "--batch-check=%(objecttype)"];
        let out = self.observe(&verb, input.as_bytes())?;
        let out = String::from_utf8_lossy(&out);
        if out.lines().count() != asked.len() {
            return Err(io::Error::other(
                "git cat-file did not answer each question",
            ));
        }
        let there = (asked.iter().zip(out.lines())).filter(|(_, said)| !said.ends_with(" missing"));
        Ok(there.map(|((_, folder), _)| *folder).collect())
    }

    /// The settings that say what git lists, from each file that can hold them.
    pub fn core_settings(&self) -> io::Result<Vec<u8>> {
        self.observe(&["config", "-z", "--get-regexp", "^core\\."], &[])
    }

    /// The resolved commit, without enumerating changes or refreshing the index.
    /// Pin both HEAD queries here: a broken HEAD can otherwise make git
    /// silently answer for the enclosing checkout.
    pub fn head_matches(&self, expected: &str) -> io::Result<bool> {
        let raw = self.observe(&["--git-dir=.git", "rev-parse", "--verify", "HEAD"], &[])?;
        Ok(raw.strip_suffix(b"\n") == Some(expected.as_bytes()))
    }

    /// Recheck an unborn branch without listing the worktree. A first commit
    /// changes the oid from `(initial)` even if the ref name has not changed.
    pub fn branch_status(&self) -> io::Result<Vec<u8>> {
        self.observe(
            &[
                "--git-dir=.git",
                "status",
                "--porcelain=v2",
                "--branch",
                "--no-ahead-behind",
                "-z",
                "--untracked-files=no",
                "--ignore-submodules=all",
                "--",
                ":(exclude,glob)**",
            ],
            &[],
        )
    }

    pub fn object_format(&self) -> io::Result<squeal_keys::files::ObjectFormat> {
        use squeal_keys::files::ObjectFormat;
        match self
            .observe(&["rev-parse", "--show-object-format"], &[])?
            .as_slice()
        {
            b"sha1\n" => Ok(ObjectFormat::Sha1),
            b"sha256\n" => Ok(ObjectFormat::Sha256),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "unknown git object format",
            )),
        }
    }
}
