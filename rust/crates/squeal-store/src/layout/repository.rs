//! The text rules of `repositoryRootOf` (`src/core/daemon/user-config.ts`), with no I/O: the
//! git dir a `.git` file names and the `core.worktree` a common dir's `config` names. The caller
//! reads both files under its own bounds. `squeal-remote`'s `daemon_lane` keeps its own copy of
//! the config parser, which differs from TypeScript's at the edges (032-372 notes).

use std::path::{Path, PathBuf};

use squeal_keys::js::is_js_whitespace;

use super::{gitdir_line, normalize};

/// `gitDirOf` past its read: the git dir a `.git` file's `text` names, resolved against `root`
/// by text, as [`super::git_dir_of`] resolves it. `None` without a `gitdir:` line.
pub fn git_dir_named(root: &Path, text: &str) -> Option<PathBuf> {
    gitdir_line(text).map(|dir| normalize(&root.join(dir)))
}

/// `coreWorktree(commonDir)` past its read: `core.worktree` in the common dir's `config` text,
/// resolved against `common_dir`, by TypeScript's line rules, not git's: a section header
/// `/^\s*\[\s*([^\]\s"]+)/` (a header it cannot read keeps the section before it) and the first
/// `/^\s*worktree\s*=\s*(.*?)\s*$/i` in `[core]` with a nonempty value, one pair of quotes
/// around it removed.
pub fn core_worktree_named(common_dir: &Path, config: &str) -> Option<PathBuf> {
    let mut core = false;
    for line in config.split('\n') {
        if let Some(section) = section(line) {
            core = section.to_lowercase() == "core";
            continue;
        }
        if let Some(value) = core.then(|| worktree_value(line)).flatten() {
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(value);
            return Some(normalize(&common_dir.join(value)));
        }
    }
    None
}

/// `/^\s*\[\s*([^\]\s"]+)/`'s capture.
fn section(line: &str) -> Option<&str> {
    let rest = line
        .trim_start_matches(is_js_whitespace)
        .strip_prefix('[')?;
    let rest = rest.trim_start_matches(is_js_whitespace);
    let end = rest
        .find(|c: char| c == ']' || c == '"' || is_js_whitespace(c))
        .unwrap_or(rest.len());
    (end > 0).then(|| &rest[..end])
}

/// `/^\s*worktree\s*=\s*(.*?)\s*$/i`'s capture when it is nonempty. `.` takes no line
/// terminator, so a `\r`, U+2028 or U+2029 before the value's end is no match.
fn worktree_value(line: &str) -> Option<&str> {
    let rest = line.trim_start_matches(is_js_whitespace);
    let key = rest.get(..8)?;
    if !key.eq_ignore_ascii_case("worktree") {
        return None;
    }
    let rest = rest[8..]
        .trim_start_matches(is_js_whitespace)
        .strip_prefix('=')?;
    let value = rest.trim_matches(is_js_whitespace);
    let terminator = value.contains(['\r', '\u{2028}', '\u{2029}']);
    (!value.is_empty() && !terminator).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core(config: &str) -> Option<PathBuf> {
        core_worktree_named(Path::new("/r/.git/modules/m"), config)
    }

    #[test]
    fn reads_core_worktree_by_typescript_line_rules() {
        let at = |p: &str| Some(PathBuf::from(p));
        assert_eq!(core("[core]\n\tworktree = ../../../m\n"), at("/r/m"));
        assert_eq!(core("[CORE]\nWorkTree=\"/x/y/\"\n"), at("/x/y"));
        assert_eq!(
            core("[core \"sub\"]\nworktree = a\r\n"),
            at("/r/.git/modules/m/a")
        );
        assert_eq!(core("[user]\nworktree = a\n"), None);
        assert_eq!(core("[core]\nworktree =   \n"), None);
        // An empty pair of quotes is a value: the common dir itself.
        assert_eq!(core("[core]\nworktree = \"\"\n"), at("/r/.git/modules/m"));
        // The first one wins, as TypeScript returns at the first match.
        assert_eq!(
            core("[core]\nworktree = a\nworktree = b\n"),
            at("/r/.git/modules/m/a")
        );
    }

    #[test]
    fn differs_from_the_remote_copy_where_typescript_does() {
        // A header TypeScript cannot read keeps the section before it.
        assert_eq!(
            core("[core]\n[]\nworktree = a"),
            Some(PathBuf::from("/r/.git/modules/m/a"))
        );
        assert_eq!(core("[user]\n[\"x\"]\nworktree = a"), None);
        // JavaScript's `\s`: a no-break space and U+FEFF are whitespace, NEL is not.
        assert_eq!(
            core("\u{FEFF}[core]\n\u{A0}worktree\u{A0}=\u{A0}a\u{A0}"),
            Some(PathBuf::from("/r/.git/modules/m/a"))
        );
        assert_eq!(core("[core]\n\u{85}worktree = a"), None);
        // `.` stops at a line terminator inside the value.
        assert_eq!(core("[core]\nworktree = a\rb\n"), None);
        assert_eq!(core("[core]\nworktree = a\u{2028}b\n"), None);
    }

    #[test]
    fn names_the_git_dir_of_a_dot_git_file() {
        let root = Path::new("/w/linked");
        assert_eq!(
            git_dir_named(root, "gitdir: ../main/.git/worktrees/linked\n"),
            Some(PathBuf::from("/w/main/.git/worktrees/linked"))
        );
        assert_eq!(
            git_dir_named(root, "gitdir: /abs/x\n"),
            Some(PathBuf::from("/abs/x"))
        );
        assert_eq!(git_dir_named(root, "nothing here\n"), None);
    }
}
