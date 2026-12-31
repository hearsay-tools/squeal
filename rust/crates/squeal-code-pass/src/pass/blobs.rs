//! One count per distinct (blob, language), even across worktrees. Never hold a
//! statement or a transaction while obtaining bytes or invoking tree-sitter.
use super::{Entry, Id, Pass, Read, Round, meta::Meta, shelf::Shelf, shelf::Shelved};
use crate::count::{FileCount, Language, count_file};
use crate::store::CountRow;
use rusqlite::Result;
use squeal_keys::files::blob_hash;
use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

/// So many parts of a judgement are counted together. Smaller ones let less
/// be counted twice, but a worktree alone pays for each look and commit.
const SHARED: usize = 4;
/// So many counts of others are read at once.
const TAKEN: usize = 256;
type Group = Vec<usize>;
fn groups(entries: &[Entry]) -> Vec<Group> {
    let mut groups = Vec::<Group>::new();
    let mut known = HashMap::new();
    for (i, e) in entries.iter().enumerate() {
        let Some(file) = &e.file else { continue };
        if file.too_big {
            continue;
        }
        let group = known
            .entry((&file.blob, &file.language))
            .or_insert_with(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
        groups[*group].push(i);
    }
    groups
}
fn key(entries: &[Entry], group: &[usize]) -> (String, Language) {
    let file = entries[group[0]].file.as_ref().unwrap();
    (file.blob.clone(), Language::of(&file.path).unwrap())
}
/// What had no count when the pass began.
#[derive(Default)]
pub(super) struct Counted {
    /// Has one now, of this pass or of another worktree.
    pub files: usize,
    /// Not stored yet.
    pub rows: Vec<CountRow>,
}

struct Counter<'a, 'p, R> {
    p: &'a mut Pass,
    r: &'a mut Round<'p>,
    entries: &'a mut [Entry],
    meta: &'a mut Meta,
    retry: &'a mut HashSet<Id>,
    read: R,
}
impl<R: FnMut(&str) -> Read> Counter<'_, '_, R> {
    fn give(&mut self, group: &[usize], row: &CountRow) -> Result<()> {
        self.keep(group, row.decode()?);
        Ok(())
    }
    /// A judgement needs no list of decisions, which is large for a whole tree.
    fn keep(&mut self, group: &[usize], mut count: FileCount) {
        for f in &mut count.functions {
            f.decisions = Default::default();
        }
        let count = Arc::new(count);
        for &i in group {
            self.entries[i].count = Some(count.clone());
        }
    }
    fn count(&mut self, group: &[usize]) -> Option<CountRow> {
        let (blob, lang) = key(self.entries, group);
        let ids = group.iter().map(|&i| self.entries[i].id);
        let due: Vec<_> = ids
            .filter(|&id| self.meta.may_count(id, &blob, self.r.at))
            .collect();
        let path = &self.entries[group[0]].file.as_ref().unwrap().path;
        match (!due.is_empty()).then(|| (self.read)(path)) {
            Some(Read::Bytes(bytes)) if blob_hash(&bytes, self.p.format) == blob => {
                let text = String::from_utf8_lossy(&bytes);
                let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
                let count = count_file(text, lang, Some(&blob));
                let row = CountRow::encode(&count);
                self.keep(group, count);
                return Some(row);
            }
            Some(Read::Link) => {
                for &i in group {
                    self.entries[i].file = None;
                }
                return None;
            }
            Some(Read::Failed(error)) => {
                for id in due {
                    self.meta.fail(self.p, self.r, id, &blob, &error);
                }
            }
            Some(_) => {
                let ids = group.iter().map(|&i| self.entries[i].id);
                self.retry.extend(ids);
            }
            None => (),
        }
        for &i in group {
            self.entries[i].skipped = true;
        }
        None
    }
}

/// Many files are counted in parts, each stored at once. So worktrees that
/// start together share the work, and a pass that is replaced leaves what it
/// counted to the next one. Nobody owns a file and nobody waits: before each
/// part it looks which files another worktree or daemon has counted since.
/// Each worktree has an order of its own, or all would count the same part
/// at the same time (032-1314).
pub(super) fn count_missing(
    p: &mut Pass,
    r: &mut Round,
    entries: &mut [Entry],
    meta: &mut Meta,
    retry: &mut HashSet<Id>,
    read: impl FnMut(&str) -> Read,
    shelf: &mut dyn Shelf,
) -> Result<Counted> {
    let mut c = Counter {
        p,
        r,
        entries,
        meta,
        retry,
        read,
    };
    let mut missing = Vec::new();
    for group in groups(c.entries) {
        let (blob, lang) = key(c.entries, &group);
        // An edit compares with it too.
        let row = if c.r.mode == "edit" {
            c.r.db.count(&blob, lang).cloned()
        } else {
            c.r.db.take(&blob, lang)
        };
        match row {
            Some(row) => c.give(&group, &row)?,
            None => missing.push(group),
        }
    }
    let size = SHARED * c.p.part_files.max(1);
    let mut done = Counted::default();
    // Too few to share. They are stored with the states.
    let mut rest = missing;
    if rest.len() > size {
        let mut parts: Vec<_> = rest.chunks(size).enumerate().collect();
        parts.sort_by_cached_key(|(n, _)| {
            let mut order = DefaultHasher::new();
            (&c.p.w, n).hash(&mut order);
            order.finish()
        });
        let mut taken = Vec::new();
        for (_, part) in parts {
            let keys: Vec<_> = part.iter().map(|g| key(c.entries, g)).collect();
            let known = Shelved::known(shelf, &keys)?;
            let mut rows = Vec::new();
            for (group, known) in part.iter().zip(known) {
                if known {
                    taken.push(group.clone());
                } else {
                    rows.extend(c.count(group));
                }
            }
            if !rows.is_empty() {
                done.files += rows.len();
                shelf.write(Shelved { rows, at: c.r.at })?;
                c.p.shelved = true;
            }
        }
        // Now their text, in the order of the store: together that is one walk
        // over it (032-1271), and only a part of it is in memory.
        taken.sort_by_cached_key(|g| key(c.entries, g).0);
        rest = Vec::new();
        for part in taken.chunks(TAKEN) {
            let keys: Vec<_> = part.iter().map(|g| key(c.entries, g)).collect();
            let rows = Shelved::rows(shelf, &keys)?;
            for (group, key) in part.iter().zip(keys) {
                match rows.get(&key) {
                    Some(row) => {
                        c.give(group, row)?;
                        done.files += 1;
                    }
                    // It was there and is gone.
                    None => rest.push(group.clone()),
                }
            }
        }
    }
    done.rows = rest.iter().filter_map(|group| c.count(group)).collect();
    done.files += done.rows.len();
    Ok(done)
}
