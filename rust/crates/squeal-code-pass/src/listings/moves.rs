//! Compare Git's end-of-run view with the key's start-of-run file membership.

use super::{
    ancestors, byte_names, git, linked_files, listing_directories, listing_pathspecs, names,
    text_name, unique,
};
use std::collections::HashSet;
use std::io;
use std::path::Path;

/// Which requested listings gained or lost files? A failed read is not proof of stability.
/// `before` is the snapshot from `files_below`. No store read is held while Git runs.
pub fn listing_moves<'a>(
    root: &Path,
    before: &[&str],
    listings: &[&'a str],
    extra: &[&str],
) -> io::Result<Vec<&'a str>> {
    if listings.is_empty() {
        return Ok(Vec::new());
    }
    let directories = listing_directories(listings);
    let specs = listing_pathspecs(&directories);
    let keys = directories.iter().map(|dir| dir.as_bytes()).collect();
    let list = |options: &[&str]| {
        let mut args = vec!["--literal-pathspecs", "ls-files", "-z"];
        args.extend_from_slice(options);
        args.extend_from_slice(&specs);
        git::read(root, &args)
    };
    let staged = list(&["--stage"])?;
    let others = list(&["--others", "--exclude-standard"])?;
    let deleted = list(&["--deleted"])?;
    let gone: HashSet<_> = byte_names(&deleted).into_iter().collect();
    let mut now = Vec::new();
    let mut links = Vec::new();
    for entry in byte_names(&staged) {
        let mut fields = entry.splitn(2, |b| *b == b'\t');
        let header = fields.next().unwrap();
        let name = fields
            .next()
            .ok_or_else(|| io::Error::other("missing Git stage name"))?;
        if header.starts_with(b"160000 ") || gone.contains(name) || !names::below(name, &keys) {
            continue;
        }
        now.push(name);
        if header.starts_with(b"120000 ") {
            links.extend(text_name(name));
        }
    }
    for name in names::names_below(&byte_names(&others), &keys) {
        if !name.ends_with(b"/") {
            now.push(name);
            links.extend(text_name(name));
        }
    }
    let linked = if links.is_empty() {
        Vec::new()
    } else {
        linked_files(root, &links, extra)?
    };
    let asked: HashSet<_> = listings.iter().copied().collect();
    now.extend(
        linked
            .iter()
            .map(|p| p.as_os_str().as_encoded_bytes())
            .filter(|name| ancestors(name).any(|p| asked.contains(p))),
    );
    let previous: HashSet<_> = before.iter().map(|path| path.as_bytes()).collect();
    let present: HashSet<_> = now.iter().copied().collect();
    let removed = before
        .iter()
        .map(|path| path.as_bytes())
        .filter(|path| !present.contains(path));
    let added = now.into_iter().filter(|path| !previous.contains(path));
    Ok(unique(
        removed
            .chain(added)
            .flat_map(ancestors)
            .filter_map(|listing| asked.get(listing).copied()),
    ))
}
