//! 032-1343. What the commit of a CI run has at these names.
use crate::{primitives::git_oid, scratch::Scratch, stop_facts::tree::bounded_git};
use squeal_worktree::WorktreeEnv;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

/// More names than one command should take. The tests run here then.
const NAMES: usize = 500;

/// Plain files only. Empty if Git does not know the commit, as in a shallow
/// clone, or does not answer in time.
pub(crate) fn blobs(
    scratch: &Scratch,
    env: &WorktreeEnv,
    commit: &str,
    names: &[&str],
) -> HashMap<String, String> {
    if !git_oid(commit.as_bytes()) || names.is_empty() || names.len() > NAMES {
        return HashMap::new();
    }
    let mut args = vec!["ls-tree", "-z", "--full-tree", commit, "--"];
    args.extend(names);
    let end = Instant::now() + Duration::from_secs(1);
    match bounded_git(scratch, env, end, &args, 1 << 20) {
        Some((0, out)) => parse(&out),
        _ => HashMap::new(),
    }
}

/// `<mode> <type> <id>\t<name>\0`. A link is no file with this content.
fn parse(out: &[u8]) -> HashMap<String, String> {
    let entry = |line: &[u8]| {
        let (entry, name) = std::str::from_utf8(line).ok()?.split_once('\t')?;
        let id =
            (entry.strip_prefix("100644 blob ")).or_else(|| entry.strip_prefix("100755 blob "))?;
        Some((name.to_owned(), id.to_owned()))
    };
    out.split(|&b| b == 0).filter_map(entry).collect()
}

#[test]
fn only_plain_files_have_a_blob() {
    let out = b"100644 blob aa\ta b.mjs\x00100755 blob bb\tx/run\x00120000 blob cc\tlink\0\
        040000 tree dd\tfolder\x00160000 commit ee\tmodule\0";
    let blobs = parse(out);
    assert_eq!(blobs.len(), 2);
    assert_eq!((&*blobs["a b.mjs"], &*blobs["x/run"]), ("aa", "bb"));
}
