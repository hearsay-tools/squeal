//! 032-1385. Which of the folders that tests list are as the last look read them?
//! One file that somebody writes brings a look, and that look walks only to what
//! is around the file. So it asks here about all the other folders: one visit for
//! each, without reading and sorting their names again.
use super::{
    again::{Nested, Way},
    inspect::Root,
    path,
    split::Threads,
    views::{Directory, Read, Views, bare},
};
use crate::revision::Ledger;
use rustix::fs;
use std::{io, path::Path};

/// So many folders are read again rather than asked once more.
const FEW: usize = 8;

type Known<'a> = (&'a Path, Directory, &'a Read);

/// Those of `dirs` that are as `views` has them, by the rule of [`Read::holds`].
/// The caller has checked that the times of this disk prove something
/// ([`Root::trusts_times`]) and that no event was lost.
pub(super) fn settled(
    threads: Threads,
    root: &Root,
    ledger: &Ledger,
    views: &Views,
    dirs: Vec<Directory>,
    at: i64,
) -> Vec<Directory> {
    let known = |dir| {
        Some((
            path(bare(ledger, dir).ok()?.as_bytes()),
            dir,
            views[&dir].as_ref()?,
        ))
    };
    let mut dirs: Vec<Known> = dirs.into_iter().filter_map(known).collect();
    dirs.sort_unstable_by_key(|known| known.0);
    let parts = threads.each(&dirs, |part| ask(root, part, at, &|_| ()));
    parts.into_iter().flatten().collect()
}

/// In path order. Somebody may write into one of these folders all the time, and
/// then nothing counts that was asked on a way through it. So the others are
/// asked without it. `asked` comes after each.
fn ask(root: &Root, dirs: &[Known], at: i64, asked: &dyn Fn(&Path)) -> Vec<Directory> {
    if let Ok(same) = visit(root, dirs, at, asked) {
        return same;
    }
    if dirs.len() <= FEW {
        return Vec::new();
    }
    let (some, others) = dirs.split_at(dirs.len() / 2);
    let mut same = ask(root, some, at, asked);
    same.extend(ask(root, others, at, asked));
    same
}

fn visit(
    root: &Root,
    dirs: &[Known],
    at: i64,
    asked: &dyn Fn(&Path),
) -> io::Result<Vec<Directory>> {
    let mut way = Way::new(root, Nested::Told);
    let mut same = Vec::new();
    for &(name, dir, read) in dirs {
        let holds = match way.enter(name)? {
            None => read.holds(&fs::fstat(way.here())?, at),
            Some(entry) => read.still_none(&entry),
        };
        if holds && !way.nested() {
            same.push(dir);
        }
        asked(name);
    }
    way.end()?;
    Ok(same)
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
