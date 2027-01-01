//! Takes out of the shared record of reads what the walks name by themselves
//! (032-1347). The betas up to 266 wrote it there, seven times as much as the
//! stable release. A record is one value, so it goes with one write, which
//! costs what each growth of it did before. All the rest is done outside.
//!
//! A name goes only if the walk behind every key of its test has it, in all
//! worktrees. So no key that is stored moves. One that is not stored, of a
//! worktree that was edited while it slept, can cost that test one run.
use super::*;
use crate::{inventory::without, writer::snapshot};
use rusqlite::{OptionalExtension, Result, Transaction};
use squeal_json::parse;
use squeal_store::decode::inflate_raw;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::{Path, PathBuf},
    rc::Rc,
};

/// A record that grew by less since the last look has little to give.
const LEAST: i64 = 64 * 1024;
/// Then a name can go that a worktree without a key kept until now.
const DAY: Duration = Duration::from_hours(24);
/// A run can grow the record between the read and the write.
const TRIES: usize = 3;
/// Keys of one read.
const WALKS: usize = 16;

/// Which version of the record this is. Each release only lets it grow, and
/// this one counts that.
#[derive(Clone, Copy, PartialEq)]
struct Seen {
    stamp: u64,
    length: i64,
}

fn seen(tx: &Transaction<'_>, key: &str) -> Result<Option<Seen>> {
    let sql = "SELECT octet_length(value) FROM meta WHERE key=?";
    let length = tx.query_row(sql, [key], |r| r.get(0)).optional()?;
    let stamp = crate::inventory::stamp(tx)?;
    Ok(length.map(|length| Seen { stamp, length }))
}

/// The names that each test file's walks have in common, by their place.
#[derive(Default)]
struct Walked {
    names: HashMap<Rc<str>, u32>,
    files: HashMap<String, Vec<u32>>,
}

impl Walked {
    /// Of the next key of a file. The first one brings the names.
    fn meet(&mut self, file: &str, walk: &[String]) {
        if let Some(held) = self.files.get_mut(file) {
            let walk: HashSet<_> = walk.iter().filter_map(|p| self.names.get(&**p)).collect();
            held.retain(|name| walk.contains(name));
            return;
        }
        let mut all: Vec<_> = (walk.iter())
            .map(|path| {
                let next = self.names.len() as u32;
                *self.names.entry(path.as_str().into()).or_insert(next)
            })
            .collect();
        all.sort_unstable();
        self.files.insert(file.to_owned(), all);
    }

    fn brief(&self, raw: &str) -> Option<String> {
        without(raw, |file| {
            let held = self.files.get(file)?;
            Some(Box::new(move |path| {
                let name = self.names.get(path);
                name.is_some_and(|name| held.binary_search(name).is_ok())
            }))
        })
    }
}

/// The modules of a stored walk. None: it says nothing of them.
fn modules(tx: &Transaction<'_>, project: &str, path: &str, key: &str) -> Result<Vec<String>> {
    let sql = "SELECT imports FROM test_file_imports WHERE project=? AND path=? AND key=?";
    let packed: Option<Vec<u8>> =
        (tx.query_row(sql, [project, path, key], |r| r.get(0))).optional()?;
    let graph = packed
        .and_then(|bytes| inflate_raw(&bytes).ok())
        .and_then(|raw| parse(&String::from_utf8(raw).ok()?).ok());
    let rows = graph.as_ref().and_then(|g| g.as_array());
    let names = rows.into_iter().flatten().filter_map(|row| row[0].as_str());
    Ok(names.map(str::to_owned).collect())
}

/// Whether a part of the path is a link in one of the worktrees. Such a name
/// gives a key the real file as well, and only the record has it.
#[derive(Default)]
struct Links {
    roots: Vec<PathBuf>,
    known: HashMap<PathBuf, bool>,
}

impl Links {
    fn on(&mut self, path: &Path) -> bool {
        if path.as_os_str().is_empty() {
            return false;
        }
        if let Some(&known) = self.known.get(path) {
            return known;
        }
        let on = path.parent().is_some_and(|up| self.on(up))
            || (self.roots.iter()).any(|root| root.join(path).is_symlink());
        self.known.insert(path.into(), on);
        on
    }
}

impl Cleaner<'_> {
    pub(super) fn brief(&mut self) -> io::Result<()> {
        let records = self.read(Main, |tx, _| {
            tx.prepare(
                "SELECT substr(key,10),octet_length(value) FROM meta WHERE key GLOB 'observed.*'",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<(String, i64)>>>()
        })?;
        for (project, length) in records {
            let last = self.briefed.get(&project);
            if last.is_some_and(|(old, at)| length <= old * 5 / 4 + LEAST && at.elapsed() < DAY) {
                continue;
            }
            let walked = self.walked(&project)?;
            for _ in 0..TRIES {
                if let Some(length) = self.shorten(&project, &walked)? {
                    self.briefed.insert(project, (length, Instant::now()));
                    break;
                }
            }
        }
        Ok(())
    }

    fn walked(&mut self, project: &str) -> io::Result<Walked> {
        let roots: Vec<(String, String)> = self.read(Main, |tx, _| {
            tx.prepare("SELECT id,root FROM worktrees ORDER BY id")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect()
        })?;
        let mut keys = BTreeSet::new();
        let mut links = Links::default();
        for (id, root) in roots {
            let root = PathBuf::from(root);
            if !root.is_dir() {
                continue;
            }
            let own: Vec<(String, String)> = self.read(Main, |tx, _| {
                tx.prepare(
                    "SELECT path,key FROM test_file_keys
                    WHERE worktree_id=? AND project=? AND key IS NOT NULL",
                )?
                .query_map([&*id, project], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect()
            })?;
            if !own.is_empty() {
                links.roots.push(root);
            }
            keys.extend(own);
        }
        let keys: Vec<_> = keys.into_iter().collect();
        let mut walked = Walked::default();
        for some in keys.chunks(WALKS) {
            let walks = self.read(Main, |tx, _| {
                let walks = some
                    .iter()
                    .map(|(path, key)| modules(tx, project, path, key));
                walks.collect::<Result<Vec<_>>>()
            })?;
            for ((path, _), walk) in some.iter().zip(walks) {
                walked.meet(path, &walk);
            }
        }
        let mut behind = HashSet::new();
        for (name, id) in &walked.names {
            self.going()?;
            if links.on(Path::new(&**name)) {
                behind.insert(*id);
            }
        }
        for held in walked.files.values_mut() {
            held.retain(|name| !behind.contains(name));
        }
        Ok(walked)
    }

    /// How long it is now. None: it grew meanwhile.
    fn shorten(&mut self, project: &str, walked: &Walked) -> io::Result<Option<i64>> {
        self.moment()?;
        let start = Instant::now();
        let key = format!("observed.{project}");
        let found = snapshot(&self.service.scratch, Main, |tx| {
            let Some(seen) = seen(tx, &key)? else {
                return Ok(None);
            };
            let sql = "SELECT value FROM meta WHERE key=?";
            let raw: String = tx.query_row(sql, [&key], |r| r.get(0))?;
            Ok(Some((seen, raw)))
        })?;
        self.pause(start)?;
        let Some((before, raw)) = found else {
            return Ok(Some(0));
        };
        let brief = walked.brief(&raw);
        drop(raw);
        let worth = |brief: &String| (brief.len() as i64) < before.length - before.length / 16;
        let Some(brief) = brief.filter(worth) else {
            return Ok(Some(before.length));
        };
        self.moment()?;
        let (start, length) = (Instant::now(), brief.len() as i64);
        let job = Job::new("cleaner", Priority::Prune, move |tx| {
            if seen(tx, &key)? != Some(before) {
                return Ok(false);
            }
            tx.execute("UPDATE meta SET value=? WHERE key=?", [&brief, &key])?;
            Ok(true)
        });
        // No step says what went. An engine that reads the record anew has all
        // that it needs, and one that has more in memory keeps it.
        let effect = || Effect::Import { observations: true };
        let done = self.write(Main, job.declared(effect))?;
        self.pause(start)?;
        Ok(done.then_some(length))
    }
}

#[cfg(test)]
#[path = "../../../tests/service/cleaner/record.rs"]
mod tests;
