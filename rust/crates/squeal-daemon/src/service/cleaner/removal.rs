//! What the three stores hold of one removed worktree, taken away in steps
//! (032-666). Its results stay: a later worktree with the same content takes
//! them, and only their age removes them.
//!
//! A stop between two steps loses nothing: the `worktrees` row goes last, so
//! the next cleaner finds the worktree again. A worktree that is back at the
//! same root ends the removal. It finds no ledger stamp, so it reads all its
//! files again, and refuses each result whose rows no longer fit its witness.
use crate::{
    consumers, context, lifecycle,
    scratch::Scratch,
    writer::{Effect, Job, Priority, snapshot, snapshot_unless},
};
use rusqlite::{OptionalExtension, Result, Transaction, params_from_iter, types::Value as Cell};
use squeal_json::{Value, parse};
use squeal_store::{
    StoreKind::{self, Code, Lint, Main},
    layout::normalize,
};
use std::{
    collections::VecDeque,
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Of one step: at most this many rows, and no new part after this time.
pub(super) const ROWS: usize = 256;
pub(super) const HOLD: Duration = Duration::from_millis(50);
const PART: usize = 32;

const TABLES: [(StoreKind, &str); 20] = [
    (Code, "files"),
    (Code, "states"),
    (Code, "views"),
    (Code, "transitions"),
    (Lint, "states"),
    (Lint, "views"),
    (Lint, "transitions"),
    (Main, "test_file_keys"),
    (Main, "known_states"),
    (Main, "transitions"),
    (Main, "consumer_views"),
    (Main, "file_hashes"),
    (Main, "revisions"),
    (Main, "worktree_listing_views"),
    (Main, "worktree_environment_hashes"),
    (Main, "test_file_own_walks"),
    (Main, "test_file_closure_paths"),
    (Main, "import_rekeys"),
    (Main, "state_born"),
    (Main, "request_covered_files"),
];

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Worktree {
    pub id: String,
    pub root: String,
}

impl Worktree {
    fn dot(&self) -> PathBuf {
        Path::new(&self.root).join(".git")
    }

    fn absent(&self) -> bool {
        let dot = fs::symlink_metadata(self.dot());
        dot.is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
    }

    /// Its `.git` is missing, the folder around it can be read, and git has no
    /// worktree there: it lists one that somebody deleted by hand, or whose disk
    /// is not mounted, until it is pruned. Registration demands the same file.
    pub fn gone(&self, common: &Path) -> bool {
        let around = Path::new(&self.root).parent();
        self.absent()
            && around.is_some_and(|p| fs::read_dir(p).is_ok())
            && listed(common).is_ok_and(|all| !all.contains(&self.dot()))
    }
}

/// The `.git` of each linked worktree that git knows.
fn listed(common: &Path) -> io::Result<Vec<PathBuf>> {
    let all = match fs::read_dir(common.join("worktrees")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        all => all?,
    };
    all.map(|entry| {
        let entry = entry?.path();
        let path = fs::read_to_string(entry.join("gitdir"))?;
        Ok(normalize(&entry.join(path.trim_end_matches('\n'))))
    })
    .collect()
}

/// All registered worktrees of the clone.
pub(super) fn registered(scratch: &Scratch) -> io::Result<Vec<Worktree>> {
    snapshot(scratch, Main, |tx| {
        tx.prepare("SELECT id,root FROM worktrees ORDER BY id")?
            .query_map([], |r| {
                Ok(Worktree {
                    id: r.get(0)?,
                    root: r.get(1)?,
                })
            })?
            .collect()
    })
}

#[derive(Clone)]
enum Part {
    /// What says that the ledger is whole, and the sessions.
    Proof,
    Rows(StoreKind, &'static str),
    /// Find the keys of `meta` that name the worktree.
    Find(StoreKind),
    Meta(StoreKind, Vec<String>),
    /// Its row in `worktrees`.
    Itself,
}

pub(crate) struct Removal {
    pub worktree: Worktree,
    left: VecDeque<Part>,
}

impl Removal {
    pub fn new(worktree: Worktree) -> Self {
        let rows = |kind| TABLES.iter().filter(move |(k, _)| *k == kind);
        let mut left = VecDeque::new();
        for kind in [Code, Lint, Main] {
            // A pass over code or lint starts anew without its cursor there.
            left.push_back(if kind == Main {
                Part::Proof
            } else {
                Part::Find(kind)
            });
            left.extend(rows(kind).map(|(_, table)| Part::Rows(kind, table)));
        }
        // Triggers write to `meta` for each row of the tables.
        left.extend([Part::Find(Main), Part::Itself]);
        Self { worktree, left }
    }

    /// The next write and its store. None: all is gone.
    pub fn next(
        &mut self,
        scratch: &Scratch,
        stop: impl Fn() -> bool + Clone + Send + 'static,
    ) -> io::Result<Option<(StoreKind, Job<Option<bool>>)>> {
        while let Some(Part::Find(kind)) = self.left.front() {
            let kind = *kind;
            let keys =
                snapshot_unless(scratch, kind, stop.clone(), |tx| named(tx, &self.worktree))?;
            self.left.pop_front();
            for keys in keys.chunks(ROWS).rev() {
                self.left.push_front(Part::Meta(kind, keys.to_vec()));
            }
        }
        let Some(part) = self.left.front().cloned() else {
            return Ok(None);
        };
        let kind = match &part {
            Part::Rows(kind, _) | Part::Find(kind) | Part::Meta(kind, _) => *kind,
            Part::Proof | Part::Itself => Main,
        };
        let worktree = self.worktree.clone();
        let job = Job::new(worktree.id.clone(), Priority::Prune, move |tx| {
            // Under the lock: a new worktree writes only after its `.git` is there.
            if !worktree.absent() {
                return Ok(None);
            }
            part.apply(tx, &worktree).map(Some)
        });
        Ok(Some((kind, job.declared(|| Effect::Worktree))))
    }

    /// After that write committed. False: the worktree is back.
    pub fn wrote(&mut self, done: Option<bool>) -> bool {
        if done == Some(true) {
            self.left.pop_front();
        }
        done.is_some()
    }
}

impl Part {
    /// Whether nothing is left of it.
    fn apply(&self, tx: &Transaction<'_>, w: &Worktree) -> Result<bool> {
        match self {
            Self::Find(_) => (),
            Self::Rows(kind, table) => return rows(tx, *kind, table, &w.id),
            Self::Meta(_, keys) => {
                let mut delete = tx.prepare("DELETE FROM meta WHERE key=?")?;
                for key in keys {
                    delete.execute([key])?;
                }
            }
            Self::Proof => {
                tx.execute(
                    "DELETE FROM meta WHERE key>'dev.ledger.'||?1||'.' AND key<'dev.ledger.'||?1||'/'",
                    [&w.id],
                )?;
                tx.execute("DELETE FROM consumers WHERE worktree_id=?", [&w.id])?;
            }
            Self::Itself => {
                tx.execute("DELETE FROM worktrees WHERE id=?", [&w.id])?;
            }
        }
        Ok(true)
    }
}

/// Find some rows of a worktree by an index, and delete one by its key. In one
/// statement, `IN (SELECT ... LIMIT)` reads the whole table for some keys.
fn statements(tx: &Transaction<'_>, table: &str) -> Result<[String; 2]> {
    let (key, marks): (String, String) = tx.query_row(
        "SELECT group_concat(name),group_concat('?') FROM pragma_table_info(?) WHERE pk>0",
        [table],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok([
        format!("SELECT {key} FROM {table} WHERE worktree_id=? LIMIT {PART}"),
        format!("DELETE FROM {table} WHERE ({key})=({marks})"),
    ])
}

fn rows(tx: &Transaction<'_>, kind: StoreKind, table: &str, id: &str) -> Result<bool> {
    let [find, delete] = statements(tx, table)?;
    let (mut find, mut delete) = (tx.prepare(&find)?, tx.prepare(&delete)?);
    let width = find.column_count();
    let end = Instant::now() + HOLD;
    // A key deletion may now move the list and its exact binding. Bound
    // the whole write as before, including the store's marker triggers.
    let mut parts = if table == "test_file_keys" {
        ROWS / PART / 3
    } else {
        ROWS / PART
    };
    // A pass over code stages its new rows beside the old ones.
    let staged = (kind == Code).then(|| format!("{id} recount"));
    for id in std::iter::once(id).chain(staged.as_deref()) {
        loop {
            if parts == 0 || Instant::now() >= end {
                return Ok(false);
            }
            parts -= 1;
            let found = find
                .query_map([id], |r| (0..width).map(|i| r.get(i)).collect())?
                .collect::<Result<Vec<Vec<Cell>>>>()?;
            let mut handover = crate::inventory::Handover::default();
            for key in &found {
                if table == "test_file_keys" {
                    let [_, Cell::Text(project), Cell::Text(path)] = key.as_slice() else {
                        return Err(rusqlite::Error::InvalidQuery);
                    };
                    handover.file(tx, id, project, path)?;
                }
                delete.execute(params_from_iter(key))?;
            }
            handover.finish(tx)?;
            if found.len() < PART {
                break;
            }
        }
    }
    Ok(true)
}

/// Whatever the store holds, a step reads only what it deletes.
#[cfg(test)]
pub(super) fn plans(tx: &Transaction<'_>, kind: StoreKind) -> Result<Vec<String>> {
    let mut all = vec![];
    for (_, table) in TABLES.iter().filter(|(k, _)| *k == kind) {
        for sql in statements(tx, table)? {
            let mut plan = tx.prepare(&format!("EXPLAIN QUERY PLAN {sql}"))?;
            let nulls = vec![Cell::Null; plan.parameter_count()];
            for line in plan.query_map(params_from_iter(nulls), |r| r.get(3))? {
                all.push(line?);
            }
        }
    }
    Ok(all)
}

/// An id is 16 digits of a hash, so a key that holds it is about its worktree.
/// Some rows of a session name only its generation or a digest: those first,
/// while the row that leads to them is there.
fn named(tx: &Transaction<'_>, w: &Worktree) -> Result<Vec<String>> {
    let sessions = "SELECT value FROM meta WHERE key='dev.consumer-generation:'||?";
    let sessions: Option<String> = tx.query_row(sessions, [&w.id], |r| r.get(0)).optional()?;
    let mut keys = vec![];
    if let Some(Ok(Value::Object(sessions))) = sessions.as_deref().map(parse) {
        for (slot, generation) in sessions.iter() {
            if let (Some(slot), Some(generation)) = (slot.as_str(), generation.as_str()) {
                keys.push(context::seed_key(&w.id, slot));
                keys.push(lifecycle::lines_key(generation));
                keys.push(consumers::unfinished_stop(generation));
            }
        }
    }
    let mut query =
        tx.prepare("SELECT key FROM meta WHERE instr(key,?1) OR key='oxlint.cache:'||?2")?;
    for key in query.query_map([&w.id, &w.root], |r| r.get(0))? {
        keys.push(key?);
    }
    Ok(keys)
}

#[cfg(test)]
pub(crate) fn review_remove_keys(tx: &Transaction<'_>, id: &str) -> Result<bool> { rows(tx, Main, "test_file_keys", id) }
