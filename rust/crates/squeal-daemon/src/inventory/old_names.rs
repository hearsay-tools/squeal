//! 032-1418. The betas from 148 to 221 wrote each name that an import looked for
//! and did not find into the shared record of reads, by its full name. A test that
//! loads a module from a new temporary folder asked for other ones in each run
//! (Vite takes `/tmp/x/m.mjs` for `tmp/x/m.mjs` below the project first). One store
//! had a million names. Each worktree holds them all in memory, reads them at its
//! start and asks the disk for each different one in every full look.
//!
//! Since then a run writes the topmost folder that is missing (032-957), as nothing
//! below it can come without it. This does the same once for the names of before.
//! It happens before the daemon is ready, so no load delays it, and no engine has
//! read the long record yet.
//!
//! No stored key moves: a missing name adds nothing to a key, and a folder takes
//! the place of a name only if it is missing in every worktree. If it comes later,
//! the key says so (`squeal-directory`, 032-609), with or without the name below it.
//! So no result of before answers then. It can cost a run that the name alone would
//! not have cost, so a record that would get less than an eighth shorter stays.
use super::{sets::Family, splice::changed};
use crate::{
    journal::queue::Request,
    scratch::Scratch,
    writer::{self, Job, Priority, Writer},
};
use rusqlite::OptionalExtension;
use squeal_store::StoreKind::Main;
use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
};

const MARK: &str = "dev.upgrade.032-1418";
/// Somebody else can write the record between the read and the write.
const TRIES: usize = 3;

pub(crate) fn before_ready(scratch: &Scratch, writer: &Writer) -> io::Result<()> {
    if scratch.is_live() {
        clean(scratch, writer)?;
    }
    Ok(())
}

fn clean(scratch: &Scratch, writer: &Writer) -> io::Result<()> {
    let found = writer::snapshot(scratch, Main, |tx| {
        if tx
            .prepare("SELECT 1 FROM meta WHERE key=?")?
            .exists([MARK])?
        {
            return Ok(None);
        }
        let all = |sql: &str| -> rusqlite::Result<Vec<String>> {
            tx.prepare(sql)?.query_map([], |r| r.get(0))?.collect()
        };
        Ok(Some((
            all("SELECT root FROM worktrees")?,
            all("SELECT key FROM meta WHERE key GLOB 'observed.*'")?,
        )))
    })?;
    let Some((roots, records)) = found else {
        return Ok(());
    };
    let mut roots: Vec<_> = roots.into_iter().map(PathBuf::from).collect();
    roots.retain(|root| root.is_dir());
    if roots.is_empty() && !records.is_empty() {
        return Ok(()); // Nobody can say what is missing.
    }
    for key in records {
        let mut tries = 0..TRIES;
        while !shorten(scratch, writer, &key, &roots)? {
            if tries.next().is_none() {
                return Ok(()); // The next start looks again.
            }
        }
    }
    let mark = Job::new("old names", Priority::Ledger, |tx| {
        tx.execute(
            "INSERT OR IGNORE INTO meta(key,value) VALUES (?,'1')",
            [MARK],
        )
    });
    Request::new(mark).wait(writer).map(|_| ())
}

/// False: it is another text by now.
fn shorten(scratch: &Scratch, writer: &Writer, key: &str, roots: &[PathBuf]) -> io::Result<bool> {
    let Some((_, project)) = Family::identify(key) else {
        return Ok(true);
    };
    let keys = [Family::Modules, Family::Direct].map(|family| (family, family.key(project)));
    let (raw, loaded) = writer::snapshot(scratch, Main, |tx| {
        let get = |key: &str| {
            let sql = "SELECT value FROM meta WHERE key=?";
            tx.query_row(sql, [key], |r| r.get::<_, String>(0))
                .optional()
        };
        let [modules, direct] = keys.each_ref().map(|(_, key)| get(key));
        Ok((get(key)?, [modules?, direct?]))
    })?;
    let Some(raw) = raw else {
        return Ok(true);
    };
    // The other sets of a test file name these too, and must not have more.
    let mut kept = HashSet::new();
    for ((family, _), text) in keys.iter().zip(loaded) {
        for paths in text.map_or(Ok(HashMap::new()), |text| family.decode(&text))? {
            kept.extend(paths.1);
        }
    }
    let worth = |brief: &String| brief.len() < raw.len() - raw.len() / 8;
    let Some(brief) = brief(&raw, roots, &kept).filter(worth) else {
        return Ok(true);
    };
    let key = key.to_owned();
    let job = Job::new("old names", Priority::Ledger, move |tx| {
        let sql = "UPDATE meta SET value=? WHERE key=? AND value=?";
        Ok(tx.execute(sql, (&brief, &key, &raw))? == 1)
    });
    Request::new(job).wait(writer)
}

/// The record with the topmost missing folder in the place of the names below it,
/// where that makes a list shorter.
fn brief(raw: &str, roots: &[PathBuf], kept: &HashSet<String>) -> Option<String> {
    let mut disk = Trees {
        roots: roots.iter().map(|root| (&**root, HashMap::new())).collect(),
        tops: HashMap::new(),
    };
    changed(raw, |_, paths| {
        let mut top = |path| disk.top(path).filter(|_| !kept.contains(path));
        let tops: Vec<_> = paths.iter().map(|&path| top(path)).collect();
        // One name for one other is no gain, and the folder can come without it.
        let mut below: HashMap<&str, usize> = paths.iter().map(|&path| (path, 1)).collect();
        for top in tops.iter().flatten() {
            *below.entry(top).or_default() += 1;
        }
        let new = paths.iter().zip(&tops).map(|(&path, top)| match top {
            Some(top) if below[top] > 1 => top,
            _ => path,
        });
        tops.iter().any(Option::is_some).then(|| new.collect())
    })
}

#[derive(Clone, Copy, PartialEq)]
enum There {
    Folder,
    Nothing,
    /// A file, a link, or nobody knows.
    Other,
}

/// What the worktrees have, each name asked for once.
struct Trees<'a> {
    roots: Vec<(&'a Path, HashMap<&'a str, There>)>,
    tops: HashMap<&'a str, Option<&'a str>>,
}

impl<'a> Trees<'a> {
    /// A folder above `path` that no worktree has: the topmost one of the worktree
    /// that has the most of the way to it. None if one has the folder of `path`.
    fn top(&mut self, path: &'a str) -> Option<&'a str> {
        if let Some(&known) = self.tops.get(path) {
            return known;
        }
        let top = self.look(path);
        self.tops.insert(path, top);
        top
    }

    fn look(&mut self, path: &'a str) -> Option<&'a str> {
        let odd = |part| matches!(part, "" | "." | ".." | ".git" | "node_modules");
        // A listing ends with a slash.
        if path.split('/').any(odd) {
            return None;
        }
        let mut deepest = "";
        for (root, known) in &mut self.roots {
            let above = path.match_indices('/').map(|(at, _)| &path[..at]);
            let missing = above
                .map(|dir| {
                    let there = known.entry(dir).or_insert_with(|| there(&root.join(dir)));
                    (dir, *there)
                })
                .find(|(_, there)| *there != There::Folder);
            match missing {
                Some((dir, There::Nothing)) if dir.len() > deepest.len() => deepest = dir,
                Some((_, There::Nothing)) => (),
                _ => return None,
            }
        }
        (!deepest.is_empty()).then_some(deepest)
    }
}

fn there(path: &Path) -> There {
    match path.symlink_metadata() {
        Ok(stat) if stat.is_dir() => There::Folder,
        Err(e) if e.kind() == io::ErrorKind::NotFound => There::Nothing,
        _ => There::Other,
    }
}

#[cfg(test)]
#[path = "tests/old_names.rs"]
mod tests;
