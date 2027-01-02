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
//! the place of a name only if it is missing in every worktree. Once it comes, an
//! old key of the same test can say that it is there: the test asked for the folder
//! too, and passed without the name. So the store also lists the folders that took
//! the place of names, and a key says something else for them than any key before
//! (`Names::stand_ins`). The list and the shorter record are one write.
//!
//! A folder on the list costs its tests a run for each state that has it, and the
//! results of a CI, whose keys do not know the list. So only few are on it, and
//! none that a branch has or that git ignores, as a build makes it. A record that
//! would get less than an eighth shorter stays.
use super::{
    sets::Family,
    shared::{STAND_INS, stand_ins},
    splice::changed,
};
use crate::{
    journal::queue::Request,
    scratch::Scratch,
    writer::{self, Job, Priority, Writer},
};
use rusqlite::OptionalExtension;
use squeal_json::{Value, to_string};
use squeal_store::StoreKind::Main;
use squeal_wire::tree::Tree;
use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
    time::Duration,
};

const MARK: &str = "dev.upgrade.032-1418";
/// Somebody else can write the record between the read and the write.
const TRIES: usize = 3;
/// A folder is on the list only for so many names, and only so many are.
const NAMES: usize = 32;
const FOLDERS: usize = 100;
/// For each of three questions to git, once per record.
const GIT: Duration = Duration::from_secs(10);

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
            all("SELECT root FROM worktrees ORDER BY is_main DESC,registered_at")?,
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
    let (raw, loaded, listed) = writer::snapshot(scratch, Main, |tx| {
        let get = |key: &str| {
            let sql = "SELECT value FROM meta WHERE key=?";
            tx.query_row(sql, [key], |r| r.get::<_, String>(0))
                .optional()
        };
        let [modules, direct] = keys.each_ref().map(|(_, key)| get(key));
        Ok((get(key)?, [modules?, direct?], stand_ins(tx)?))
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
    let mut disk = Trees::new(roots);
    let mut new = many(&raw, &mut disk, &kept);
    new.retain(|folder| !listed.iter().any(|f| f == folder));
    new.truncate(FOLDERS.saturating_sub(listed.len()));
    let known = known(&roots[0], &new)?;
    new.retain(|folder| !known.contains(*folder));
    let mut listed: HashSet<_> = listed.into_iter().collect();
    listed.extend(new.iter().map(|folder| folder.to_string()));
    let stands = |folder: &str| listed.contains(folder);
    let Some(brief) = brief(&raw, &mut disk, &kept, stands).filter(worth) else {
        return Ok(true);
    };
    let mut listed: Vec<_> = listed.into_iter().collect();
    listed.sort_unstable();
    let listed = to_string(&Value::from(listed));
    let key = key.to_owned();
    let job = Job::new("old names", Priority::Ledger, move |tx| {
        let sql = "UPDATE meta SET value=? WHERE key=? AND value=?";
        let done = tx.execute(sql, (&brief, &key, &raw))? == 1;
        if done {
            let sql = "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)";
            tx.execute(sql, (STAND_INS, &listed))?;
        }
        Ok(done)
    });
    Request::new(job).wait(writer)
}

/// The folders that many names are below, the ones with the most names first.
fn many<'a>(raw: &'a str, disk: &mut Trees<'a>, kept: &HashSet<String>) -> Vec<&'a str> {
    let mut below = HashMap::<&str, usize>::new();
    changed(raw, |_, paths| {
        for &path in paths.iter().filter(|path| !kept.contains(**path)) {
            if let Some(top) = disk.top(path) {
                *below.entry(top).or_default() += 1;
            }
        }
        None
    });
    let mut many: Vec<_> = below.into_iter().filter(|(_, n)| *n >= NAMES).collect();
    many.sort_unstable_by_key(|&(folder, n)| (std::cmp::Reverse(n), folder));
    many.into_iter().map(|(folder, _)| folder).collect()
}

/// Those that come and go in normal work: git ignores them, or a branch has them.
fn known(root: &Path, folders: &[&str]) -> io::Result<HashSet<String>> {
    if folders.is_empty() {
        return Ok(HashSet::new());
    }
    let mut env: Vec<_> = std::env::vars_os().collect();
    // What a partial clone left out is no reason to wait for a server.
    env.push(("GIT_NO_LAZY_FETCH".into(), "1".into()));
    let git = Tree {
        root,
        git: Path::new("/usr/bin/git"),
        env: &env,
        temp_dir: &std::env::temp_dir(),
        timeout: GIT,
    };
    let asked: String = folders.iter().map(|f| format!("{f}/\0")).collect();
    let ignored = git.raw_ignored(asked.as_bytes())?;
    let ignored = String::from_utf8_lossy(&ignored);
    let ignored = ignored.split_terminator("/\0").map(String::from);
    let on_a_tip = git.on_a_tip(folders)?.into_iter().map(String::from);
    Ok(ignored.chain(on_a_tip).collect())
}

/// The record with the topmost missing folder in the place of the names below it,
/// where it may stand for them and that makes a list shorter.
fn brief<'a>(
    raw: &'a str,
    disk: &mut Trees<'a>,
    kept: &HashSet<String>,
    stands: impl Fn(&str) -> bool,
) -> Option<String> {
    changed(raw, |_, paths| {
        let mut top = |path| {
            let top = disk.top(path).filter(|top| stands(top));
            top.filter(|_| !kept.contains(path))
        };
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
    fn new(roots: &'a [PathBuf]) -> Self {
        Self {
            roots: roots.iter().map(|root| (&**root, HashMap::new())).collect(),
            tops: HashMap::new(),
        }
    }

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
