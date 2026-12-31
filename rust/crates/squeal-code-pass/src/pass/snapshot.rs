//! Snapshot only the dirty paths on edits. Two short reads let us decode the
//! cursor and determine the scope without parsing anything inside SQLite.
use super::{
    COUNTER_VERSION, Entry, Id, Language, Pass, Policy, Read, Round, blobs, judge,
    meta::{self, Meta},
    shelf::Shelf,
    stage::Batch,
};
use crate::store::{CodeFile, CodeState, CountRow, Measure, Recount, StoreTx};
use rusqlite::{Result, Transaction};
use squeal_keys::js::compare_utf16;
use std::collections::{HashMap, HashSet, hash_map};

pub struct Cursor {
    pub(super) previous: Option<String>,
    pub(super) failed: Option<String>,
    pub(super) big: Option<String>,
    pub(super) pulled: Option<String>,
}

#[derive(Default)]
pub(super) struct Rows {
    pub files: HashMap<String, CodeFile>,
    pub states: HashMap<String, Vec<CodeState>>,
    counts: HashMap<(String, Language), Option<CountRow>>,
}
impl Rows {
    fn load(&mut self, db: &StoreTx, blob: &str, lang: Language) -> Result<()> {
        if let hash_map::Entry::Vacant(slot) = self.counts.entry((blob.into(), lang)) {
            slot.insert(db.count_row(blob, lang.as_str(), COUNTER_VERSION)?);
        }
        Ok(())
    }
    /// The counts of all these files at once, and which of them have none.
    fn load_all<'a>(
        &mut self,
        db: &StoreTx,
        files: impl Iterator<Item = (&'a CodeFile, Language)>,
    ) -> Result<()> {
        let mut blobs = Vec::new();
        for (file, lang) in files {
            blobs.push(file.blob.as_str());
            self.counts.insert((file.blob.clone(), lang), None);
        }
        for (key, row) in db.counts_of(&blobs, false)? {
            if let Some(slot) = self.counts.get_mut(&key) {
                *slot = Some(row);
            }
        }
        Ok(())
    }
    /// For the only use of it, so that its text does not stay in memory.
    pub fn take(&mut self, blob: &str, lang: Language) -> Option<CountRow> {
        self.counts.get_mut(&(blob.into(), lang))?.take()
    }
    pub fn count(&self, blob: &str, lang: Language) -> Option<&CountRow> {
        self.counts.get(&(blob.into(), lang))?.as_ref()
    }
    pub fn states(&self, path: &str) -> &[CodeState] {
        self.states.get(path).map(Vec::as_slice).unwrap_or_default()
    }
}

pub struct Plan<'a> {
    pass: &'a mut Pass,
    round: Round<'a>,
    meta: Meta,
    since: i64,
    ids: HashSet<Id>,
    entries: Vec<Entry>,
}
pub struct Snapshot<'a>(Plan<'a>, Recount);
impl Pass {
    /// Read via writer::snapshot. Serialize rounds per worktree through ack.
    pub fn read(&self, tx: &Transaction<'_>) -> Result<Cursor> {
        let db = StoreTx::new(tx);
        let get = |key| db.meta(&format!("{key}:{}", self.w));
        Ok(Cursor {
            previous: get("pass")?,
            failed: get("uncountable")?,
            big: get("tooBigEdits")?,
            pulled: get("pulled")?,
        })
    }
    /// Outside the transaction: decode retry deadlines and choose edit vs recount.
    pub fn plan<'a>(
        &'a mut self,
        cursor: Cursor,
        policy: &'a Policy,
        revision: i64,
        at: i64,
    ) -> Result<Plan<'a>> {
        let mut round = Round {
            db: Rows::default(),
            policy,
            revision,
            at,
            mode: "edit",
        };
        let previous = meta::decode(&cursor.previous);
        round.mode = meta::mode(&previous, &round.cursor(), self.switched_on);
        let since = previous["revision"].as_i64().unwrap_or(-1);
        let meta = Meta::read(self, &round, cursor);
        let ids = if round.mode == "edit" {
            self.changed
                .iter()
                .filter_map(|(&k, &rev)| (rev > since).then_some(k))
                .chain(self.retry.iter().copied())
                .chain(meta.candidates(at))
                .collect()
        } else {
            self.sources.keys().copied().collect()
        };
        let entries = self.entries(&round, &ids)?;
        Ok(Plan {
            ids,
            entries,
            pass: self,
            round,
            meta,
            since,
        })
    }
}
impl<'a> Plan<'a> {
    /// Load raw counts, prior states (including their original blobs), and files.
    pub fn read(mut self, tx: &Transaction<'_>) -> Result<Snapshot<'a>> {
        let db = StoreTx::new(tx);
        let p = &mut self.pass;
        let rows = &mut self.round.db;
        let edit = self.round.mode == "edit";
        if !edit {
            for f in db.files(&p.w)? {
                let id = p.paths.intern(&f.path);
                if !self.ids.contains(&id) {
                    self.entries.push(Entry {
                        id,
                        file: None,
                        count: None,
                        quiet: true,
                        edited_under: None,
                        skipped: false,
                    });
                }
                rows.files.insert(f.path.clone(), f);
            }
        }
        if !edit {
            let files = self.entries.iter().filter_map(|e| e.file.as_ref());
            let counted = files.filter(|f| !f.too_big);
            rows.load_all(&db, counted.map(|f| (f, Language::of(&f.path).unwrap())))?;
        }
        for entry in &self.entries {
            let path = p.paths.get(entry.id);
            let language = Language::of(path);
            if edit && let Some(file) = db.file(&p.w, path)? {
                if let Some(lang) = language {
                    rows.load(&db, &file.blob, lang)?;
                }
                rows.files.insert(file.path.clone(), file);
            }
            if let Some(file) = &entry.file
                && !file.too_big
            {
                rows.load(&db, &file.blob, language.unwrap())?;
            } else if !rows.files.contains_key(path) {
                continue;
            }
            let states = db.states(&p.w, path)?;
            if edit && let Some(lang) = language {
                for state in &states {
                    if state.measure == Measure::Complexity {
                        rows.load(&db, &state.blob, lang)?;
                    }
                }
            }
            rows.states.insert(path.into(), states);
        }
        let recount = Recount::read(&db, &p.w)?;
        Ok(Snapshot(self, recount))
    }
}
impl Snapshot<'_> {
    /// Release the read transaction first. The reader must not follow symlinks.
    /// No in-memory cursor advances until Pass::ack, even on a failed apply.
    pub fn compute(
        self,
        read: impl FnMut(&str) -> Read,
        shelf: &mut dyn Shelf,
    ) -> Result<Option<Batch>> {
        let Plan {
            pass: p,
            round: mut r,
            mut meta,
            since,
            mut entries,
            ..
        } = self.0;
        let due = meta.due(p, &r);
        if r.mode == "edit" && since == r.revision && p.retry.is_empty() && due.is_empty() {
            // Whatever `update` brings from here on is a change, not the first look.
            p.started = true;
            return Ok(None);
        }
        let due: HashSet<_> = due.into_iter().collect();
        entries.retain(|e| {
            (e.file.is_some() || r.db.files.contains_key(p.paths.get(e.id)))
                && (r.mode != "edit"
                    || p.changed.get(&e.id).is_some_and(|&rev| rev > since)
                    || p.retry.contains(&e.id)
                    || due.contains(&e.id))
        });
        // A new `Pass` knows no file, so its caller names every one as changed.
        // Keep those that differ from the stored rows (032-1218).
        if r.mode == "edit" && !p.started {
            let mut open = Vec::new();
            for e in entries {
                let settled = match &e.file {
                    Some(file) if !due.contains(&e.id) => judge::settled(&r, file)?,
                    _ => false,
                };
                if !settled {
                    open.push(e);
                }
            }
            entries = open;
        }
        entries.sort_by(|a, b| compare_utf16(p.paths.get(a.id), p.paths.get(b.id)));
        meta.big_files(p, &r, &entries, since);
        let mut retry = HashSet::new();
        let (all, wait) = (&mut entries, &mut retry);
        let counts = blobs::count_missing(p, &mut r, all, &mut meta, wait, read, shelf)?;
        let files = entries.iter().filter_map(|e| e.file.clone()).collect();
        let size = entries.len();
        entries.retain(|e| !e.skipped);
        for e in &mut entries {
            meta.judged(p, &r, e);
        }
        let judged = judge::judge(p, &r, &entries)?;
        let mut batch = Batch::new(p, &r, judged, size, counts, &meta, self.1)?;
        batch.files = files;
        batch.retry = retry;
        Ok(Some(batch))
    }
}
