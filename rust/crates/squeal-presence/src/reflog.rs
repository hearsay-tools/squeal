//! What moved `HEAD`, from the end of its reflog and without git (032-742).

use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

use squeal_store::layout::git_dir_of;

/// Some hundred lines. More moves than that are not known.
const TAIL: u64 = 64 * 1024;

/// Whether each move of `HEAD` from `from` to `to` only went to a commit that
/// was there before: a checkout, a reset, a rebase or a pull. `false` when one of
/// them made a commit, has words that git does not use, or is not known.
pub fn only_switched(root: &Path, from: &str, to: &str) -> bool {
    let tail = || {
        let git = git_dir_of(root).ok()??;
        let mut log = File::open(git.join("logs/HEAD")).ok()?;
        let len = log.metadata().ok()?.len();
        log.seek(SeekFrom::Start(len.saturating_sub(TAIL))).ok()?;
        let mut text = vec![];
        log.take(TAIL).read_to_end(&mut text).ok()?;
        Some(String::from_utf8_lossy(&text).into_owned())
    };
    from != to && tail().is_some_and(|text| switches(&text, from, to))
}

/// Backwards from the last line. Each has to begin where the one before ends.
fn switches(log: &str, from: &str, to: &str) -> bool {
    let mut at = to;
    // Git ends each line. One without an end is still being written.
    let Some(log) = log.strip_suffix('\n') else {
        return false;
    };
    for line in log.rsplit('\n') {
        let Some((moved, words)) = line.split_once('\t') else {
            return false;
        };
        let mut shas = moved.split(' ');
        let (Some(old), Some(new)) = (shas.next(), shas.next()) else {
            return false;
        };
        if new != at || !switch(words) {
            return false;
        }
        if old == from {
            return true;
        }
        at = old;
    }
    false
}

/// `GIT_REFLOG_ACTION` and other tools can say anything here.
fn switch(words: &str) -> bool {
    let command = |name| {
        let rest = words.strip_prefix(name);
        rest.is_some_and(|rest: &str| rest.starts_with([' ', ':']))
    };
    words.starts_with("checkout: moving from ")
        || words.starts_with("reset: moving to ")
        || command("rebase")
        || command("pull")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(moves: &[(&str, &str, &str)]) -> String {
        let line = |(old, new, words): &(&str, &str, &str)| {
            format!("{old} {new} T <t@example.org> 1766700000 +0100\t{words}\n")
        };
        moves.iter().map(line).collect()
    }

    #[test]
    fn a_move_by_a_switch_alone() {
        for words in [
            "checkout: moving from main to topic",
            "reset: moving to HEAD~1",
            "rebase (finish): returning to refs/heads/topic",
            "pull: Fast-forward",
            "pull --rebase (finish): returning to refs/heads/topic",
        ] {
            let log = log(&[("0", "a", "commit (initial): x"), ("a", "b", words)]);
            assert!(switches(&log, "a", "b"), "{words}");
        }
    }

    #[test]
    fn a_commit_or_unknown_words() {
        for words in [
            "commit: checkout: moving from a to b",
            "commit (amend): x",
            "commit (merge): x",
            "cherry-pick: x",
            "revert: x",
            "merge topic: Merge made by the 'ort' strategy.",
            "rebased by a tool",
            "checkout",
            "",
        ] {
            assert!(!switches(&log(&[("a", "b", words)]), "a", "b"), "{words}");
        }
    }

    #[test]
    fn several_moves_count_back_to_the_known_head() {
        let go = "checkout: moving from x to y";
        let two = log(&[("0", "a", "commit: x"), ("a", "b", go), ("b", "c", go)]);
        assert!(switches(&two, "a", "c"));
        assert!(!switches(&two, "0", "c"), "a commit lies between");
        assert!(!switches(
            &log(&[("a", "b", "commit: x"), ("b", "c", go)]),
            "a",
            "c"
        ));
        assert!(!switches(
            &log(&[("a", "b", go), ("b", "c", "commit: x")]),
            "a",
            "c"
        ));
    }

    #[test]
    fn a_log_that_does_not_lead_there_says_nothing() {
        let go = "checkout: moving from x to y";
        assert!(!switches("", "a", "b"));
        assert!(!switches(&log(&[("a", "b", go)]), "a", "c"), "a later move");
        assert!(!switches(&log(&[("b", "c", go)]), "a", "c"), "cut off");
        assert!(!switches(&log(&[("a", "x", go), ("b", "c", go)]), "a", "c"));
        assert!(
            !switches(log(&[("a", "b", go)]).trim_end(), "a", "b"),
            "unfinished"
        );
        assert!(!switches("a b no words\n", "a", "b"));
    }
}
