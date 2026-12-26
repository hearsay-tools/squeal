//! 032-783: a daemon can end between a revision and the inventory that follows
//! it. The next one sees no change of any file, but `refined.<worktree>` says
//! that nobody has listed the revision, and that names what was edited.
use super::{claims::kill, *};
use squeal_engine::assembly::Write;

/// The edit is recorded, and no inventory follows it any more.
fn record(j: &mut Journal, path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    j.engine_mut().reconcile();
    drive(j, |j| {
        matches!(j.engine().pending(), Some((_, Write::Revision(_))))
    });
    assert!(commit(j).is_empty());
}

/// `x` has passed. Then its texts are recorded, one after the other.
fn left(texts: impl Fn(&str) -> Vec<String>, killed: bool) -> Repo {
    let (repo, _) = repo();
    let mut j = repo.start("alpha");
    published(&mut j);
    j.engine_mut().request_forced(&[x()], u64::MAX).unwrap();
    drive(&mut j, |j| {
        runs(&repo) == 1 && !j.engine().control().running
    });
    quiet(&mut j);
    let path = repo.root.join("x.test.mjs");
    let old = fs::read_to_string(&path).unwrap();
    for text in texts(&old) {
        record(&mut j, &path, &text);
    }
    if killed {
        kill(&repo, j);
    } else {
        j.retire().unwrap();
    }
    repo
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_that_no_inventory_followed_runs_once_at_the_next_start() {
    for killed in [true, false] {
        let repo = left(|old| vec![format!("{old}//1"), format!("{old}//2")], killed);
        next(&repo, "beta", 1, true).retire().unwrap();
        next(&repo, "settled", 2, false).retire().unwrap();
    }
}

/// The text is the one that has passed, so there is nothing to run.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_that_was_taken_back_runs_nothing_at_the_next_start() {
    for killed in [true, false] {
        let repo = left(|old| vec![format!("{old}//1"), old.to_owned()], killed);
        next(&repo, "beta", 1, false).retire().unwrap();
    }
}
