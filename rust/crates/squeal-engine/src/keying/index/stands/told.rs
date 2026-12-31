//! 032-1266: a text names a part of the repository only if that part changed.
use super::*;

fn at(text: &str, pointer: &str, config: &str, commit: (&str, bool)) -> KeyedGit {
    let head = Head {
        text: text.into(),
        pointer: pointer.into(),
        config: Some(match config {
            "machine" => Config::Machine,
            hash => Config::Own {
                hash: hash.into(),
                here: None,
            },
        }),
        commit: Some(Commit {
            id: commit.0.into(),
            loose: commit.1,
        }),
    };
    let wants = head.wants();
    KeyedGit { head, wants }
}

#[test]
fn only_what_changed_has_a_name() {
    const MAIN: &str = "ref: refs/heads/main";
    const TABLE: &str = "ref: refs/heads/.invalid";
    let was = || at(MAIN, "", "a none false", ("1", true));
    let nothing: &[&str] = &[];
    let cases = [
        ("nothing", was(), was(), nothing),
        (
            "pack-refs",
            was(),
            at(MAIN, "", "a none false", ("1", false)),
            nothing,
        ),
        (
            "a moved folder",
            was(),
            at(MAIN, "gitdir: ../moved", "a none false", ("1", true)),
            nothing,
        ),
        (
            "a table of refs",
            was(),
            at(MAIN, "", "a none true", ("1", true)),
            nothing,
        ),
        (
            "the machine's settings",
            was(),
            at(MAIN, "", "machine", ("1", true)),
            nothing,
        ),
        (
            "a read that failed",
            was(),
            at("none", "", "none none false", ("none", false)),
            nothing,
        ),
        (
            "refs moved to a table",
            was(),
            at(TABLE, "", "a none true", ("none", false)),
            nothing,
        ),
        (
            "a commit",
            was(),
            at(MAIN, "", "a none false", ("2", true)),
            &[GIT_COMMIT_PATH],
        ),
        (
            "a setting",
            was(),
            at(MAIN, "", "b none false", ("1", true)),
            &[GIT_CONFIG_PATH],
        ),
        (
            "a setting of the worktree",
            was(),
            at(MAIN, "", "a b false", ("1", true)),
            &[GIT_CONFIG_PATH],
        ),
        (
            "another branch with another commit",
            was(),
            at("ref: refs/heads/other", "", "a none false", ("2", true)),
            &[GIT_HEAD_PATH],
        ),
        (
            "no branch",
            was(),
            at("1", "", "a none false", ("none", false)),
            &[GIT_HEAD_PATH],
        ),
        (
            "another commit without a branch",
            at("1", "", "a none false", ("none", false)),
            at("2", "", "a none false", ("none", false)),
            nothing,
        ),
    ];
    for (what, was, now, names) in cases {
        assert_eq!(was.moved(&now), names, "{what}");
        assert_eq!(now.moved(&was), names, "{what}, and back");
        assert_eq!(was == now, what == "nothing", "{what}: the keys");
    }
}
