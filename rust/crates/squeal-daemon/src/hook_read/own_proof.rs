//! The passes that a hook holds back beside an engine that does not answer
//! (032-545), and its own proof of them (032-607). The store withdraws a key in
//! the transaction that stores an edit of its inputs, and a new one comes with
//! the rows of all of them. So a result that counts at a key was made from the
//! inputs as `file_hashes` has them, and one without a row was absent. When the
//! disk still has the same, no edit came after it.
use super::*;
use crate::ledger;
use rusqlite::{OptionalExtension, Result, Transaction, params};
use squeal_engine::revision::{Disk, FileStat, Source};
use squeal_keys::files::{IN_GIT, ObjectFormat};
use squeal_store::repos::{KEY_REVISION, TestFileRef};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

/// Kept to print the message and to settle its vote. On a used store with runs
/// that end one after another that took up to 0.3 s.
pub(super) const ROOM: Duration = Duration::from_millis(500);
/// For the files of a hook that could still ask the engine (032-640).
const FIRST: Duration = Duration::from_millis(100);
/// Of all lists of one hook. Those beyond wait for the engine.
const BYTES: usize = 4 << 20;

/// What the store has of one file. Without `inputs` it cannot be proven here.
struct Recorded {
    key: Option<String>,
    revision: i64,
    /// Before the engine last looked at the disk for it, in epoch ms.
    since: Option<i64>,
    inputs: Option<Vec<String>>,
}

#[derive(Default)]
struct Store {
    files: HashMap<TestFileRef, Recorded>,
    stats: HashMap<String, Option<FileStat>>,
}

struct Proof {
    held: Option<Held>,
    store: Store,
}

/// Of several inputs the greatest counts.
#[derive(Clone, Copy, PartialEq, PartialOrd, Eq, Ord)]
enum Look {
    Same,
    /// The hook cannot tell.
    Unknown,
    /// There where the store has none. That alone proves no change.
    New,
    Moved,
}
impl Look {
    fn proves(self) -> bool {
        self == Self::Same
    }
    /// Enough for a failure that is told as not confirmed.
    fn allows(self) -> bool {
        self < Self::New
    }
}

impl Step<'_> {
    /// Beside an engine that does not answer in time. A saved pass can be older
    /// than the last edit, so the hook proves what it can, and tells that at
    /// once. Costs nothing when no pass is held back.
    pub(super) fn add_passes(
        &self,
        env: &WorktreeEnv,
        draft: &mut delivery::Draft<'_>,
    ) -> io::Result<Option<Held>> {
        let proof = self.prove(env, draft, self.guard.end, Look::proves)?;
        Ok(proof.and_then(|p| p.held))
    }

    /// Ends `Plan::Told` for a hook whose only news are passes: all of them by
    /// its own proof, or None and the ordinary read decides (032-640). It looks
    /// at the disk again when the message is ready, so an edit beside this hook
    /// costs the proof as well.
    ///
    /// `question`: with the engine's word on them they are not marked as stale
    /// (032-926). It comes after the proof. An engine that is asked beside an
    /// edit finds the edit, and withdraws the keys that the proof compares.
    pub(crate) fn settle_passes(
        mut self,
        question: Option<&mut Question>,
    ) -> io::Result<Option<(delivery::Delta, Guard)>> {
        let Mode::Unanswered(env) = self.mode else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        let (mut draft, sides) = self.draft.take().ok_or(io::ErrorKind::InvalidInput)?;
        if draft.tells_failures() {
            return Ok(None);
        }
        let by = || self.guard.end.min(Instant::now() + ROOM + FIRST);
        let proof = self.prove(env, &mut draft, by(), Look::proves)?;
        let Some(Proof { held: None, store }) = proof else {
            return Ok(None);
        };
        let confirmed = match question {
            Some(question) => self.confirm(question, &mut draft)?,
            None => false,
        };
        let by = by();
        let delta = draft.complete(sides, None)?;
        #[cfg(test)]
        if let Some(run) = AFTER_LOOK.take() {
            run();
        }
        self.recheck()?;
        if confirmed {
            return Ok(Some((delta, self.guard)));
        }
        let looks = store.look(env.root(), by)?;
        let same = looks.values().all(|look| *look == Look::Same);
        Ok(same.then_some((delta, self.guard)))
    }

    /// Ends `Plan::Told` for a Stop whose engine did not answer in time: the
    /// failures that count at the key of now, but for files that were edited
    /// since. The agent leaves without them otherwise (032-1059). None without
    /// one. Code and lint are left for a hook with an engine.
    pub(crate) fn settle_failures(mut self) -> io::Result<Option<(delivery::Delta, Guard)>> {
        let Mode::Unanswered(env) = self.mode else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        let (mut draft, _) = self.draft.take().ok_or(io::ErrorKind::InvalidInput)?;
        let by = Instant::now() + ROOM + FIRST;
        self.prove(env, &mut draft, by, Look::allows)?;
        if !draft.tells_failures() {
            return Ok(None);
        }
        let delta = draft.complete(Default::default(), None)?;
        self.recheck()?;
        Ok(Some((delta, self.guard)))
    }

    /// None without news that is held back.
    fn prove(
        &self,
        env: &WorktreeEnv,
        draft: &mut delivery::Draft<'_>,
        by: Instant,
        proves: fn(Look) -> bool,
    ) -> io::Result<Option<Proof>> {
        let Some(told) = draft.held_back().map_err(io::Error::other)? else {
            return Ok(None);
        };
        let wt = self.guard.external().worktree();
        let store = writer::snapshot(self.scratch, StoreKind::Main, |tx| {
            Store::read(tx, wt, &told)
        })?;
        #[cfg(test)]
        if let Some(run) = BEFORE_LOOK.take() {
            run();
        }
        let looks = store.look(env.root(), by)?;
        let any = |look| looks.values().any(|l| *l == look);
        let why = if any(Look::Moved) {
            "an input changed on the disk"
        } else if any(Look::Unknown) || any(Look::New) {
            "its inputs cannot be compared here"
        } else {
            "it has no key now"
        };
        let same = looks.iter().filter(|(_, look)| proves(**look));
        let same = same.map(|(file, _)| (*file).clone()).collect();
        let held = self.add(draft, &told, same, &store, why)?;
        Ok(Some(Proof { held, store }))
    }

    /// Tells those of `proven` that the store still has as the hook read them.
    fn add(
        &self,
        draft: &mut delivery::Draft<'_>,
        told: &test_news::Told,
        mut proven: HashSet<TestFileRef>,
        store: &Store,
        why: &'static str,
    ) -> io::Result<Option<Held>> {
        let ext = self.guard.external();
        let at = |file: &TestFileRef| {
            let r = store.files.get(file)?;
            Some((r.key.clone(), r.revision))
        };
        writer::snapshot(self.scratch, StoreKind::Main, |tx| {
            let replaced = told.replaced_since(tx, ext.worktree(), at)?;
            let before = proven.len();
            proven.retain(|file| !replaced.contains(file));
            let why = if proven.len() == before {
                why
            } else {
                "its result or key changed"
            };
            let left = told.names().filter(|name| !proven.contains(*name));
            let held = Held::of(left, why);
            if !proven.is_empty() {
                draft.add_proven(tx, ext, proven)?;
            }
            Ok(held)
        })
    }
}

impl Store {
    /// The key, and the inputs it stands for: those of the test file, and the
    /// files of its project's environment, such as configurations and locks.
    fn read(tx: &Transaction<'_>, wt: &str, told: &test_news::Told) -> Result<Self> {
        // A list of paths counts for its producer, and for the same key.
        let mut files = tx.prepare(&format!(
            "SELECT k.key,{KEY_REVISION},r.created_at,t.closure_paths,w.files
             FROM test_file_keys k
             LEFT JOIN revisions r ON r.worktree_id=k.worktree_id AND r.number={KEY_REVISION}
             LEFT JOIN test_files t ON t.project=k.project AND t.path=k.path
                 AND (t.updated_by=?1 OR EXISTS (SELECT 1 FROM main.test_file_keys p WHERE
                     p.worktree_id=t.updated_by AND p.project=k.project AND p.path=k.path AND p.key=k.key))
             LEFT JOIN worktree_environment_hashes e ON e.worktree_id=?1 AND e.project=k.project
             LEFT JOIN environment_walks w ON w.project=e.project AND w.environment=e.hash
             WHERE k.worktree_id=?1 AND k.project=?2 AND k.path=?3 AND k.pending IS NULL"
        ))?;
        let mut stats = tx.prepare(
            "SELECT mtime_ms,ctime_ms,size,inode FROM file_hashes WHERE worktree_id=? AND path=?",
        )?;
        let unconfirmed = ledger::refined::unconfirmed(tx, wt)?;
        let mut store = Self::default();
        let mut left = BYTES;
        for (file, key) in told.keyed() {
            let found = files.query_row(params![wt, file.project, file.path], |r| {
                let revision = r.get(1)?;
                // The same inputs here say nothing of the machine (032-1211).
                let mut inputs = (!unconfirmed(&file.project, revision)).then(Vec::new);
                for list in [3, 4] {
                    let text = r.get_ref(list)?.as_str_or_null()?;
                    let names = text.and_then(|t| {
                        left = left.checked_sub(t.len())?;
                        paths(t)
                    });
                    inputs = inputs.zip(names).map(|(mut all, more)| {
                        all.extend(more);
                        all
                    });
                }
                Ok(Recorded {
                    key: r.get(0)?,
                    revision,
                    since: r.get(2)?,
                    inputs,
                })
            });
            let Some(found) = found.optional()?.filter(|f| f.key.as_deref() == Some(key)) else {
                continue;
            };
            for name in found.inputs.iter().flatten().chain([&file.path]) {
                if store.stats.contains_key(name) || name.ends_with('/') {
                    continue;
                }
                let row = stats.query_row([wt, name], |r| {
                    Ok(FileStat {
                        mtime_ms: r.get(0)?,
                        ctime_ms: r.get(1)?,
                        size: r.get::<_, i64>(2)? as u64,
                        inode: r.get::<_, i64>(3)? as u64,
                    })
                });
                store.stats.insert(name.clone(), row.optional()?);
            }
            store.files.insert(file.clone(), found);
        }
        Ok(store)
    }

    fn look(
        &self,
        root: &std::path::Path,
        end: Instant,
    ) -> io::Result<HashMap<&TestFileRef, Look>> {
        let mut disk = Disk::new(root, ObjectFormat::Sha1, || 0)?;
        let mut seen = HashMap::new();
        let mut of = |name: &str| {
            if Instant::now() + ROOM >= end {
                return Look::Unknown;
            }
            match (self.stats[name], disk.stat(name.as_bytes())) {
                // Many tests name a file that is not there, such as a snapshot.
                (row, Ok(now)) if now == row => Look::Same,
                (Some(_), Ok(_)) => Look::Moved,
                (None, Ok(_)) => Look::New,
                _ => Look::Unknown,
            }
        };
        let mut looks = HashMap::new();
        for (file, f) in &self.files {
            let mut all = if f.inputs.is_some() {
                Look::Same
            } else {
                Look::Unknown
            };
            for name in f.inputs.iter().flatten().chain([&file.path]) {
                let look = if name == ".git" {
                    Look::Same // Its content is in no key.
                } else if IN_GIT.contains(&name.as_str()) {
                    Look::Unknown // Wherever that is, the engine reads it.
                } else if name.ends_with('/') {
                    listing(root, name, f.since)
                } else {
                    *seen.entry(name.as_str()).or_insert_with(|| of(name))
                };
                all = all.max(look);
                if all == Look::Moved {
                    break;
                }
            }
            looks.insert(file, all);
        }
        Ok(looks)
    }
}

/// The names in a directory that a test lists, or a glob. The store has no
/// copy of them, but a directory without a change since then has the same.
fn listing(root: &std::path::Path, name: &str, since: Option<i64>) -> Look {
    use std::os::unix::fs::MetadataExt;
    let changed = std::fs::metadata(root.join(name));
    let changed = changed.map(|m| m.ctime() as f64 * 1000. + m.ctime_nsec() as f64 / 1e6);
    match (changed, since) {
        // The clock of a file system can be some ms late.
        (Ok(at), Some(since)) if at + 20. < since as f64 => Look::Same,
        _ => Look::Unknown,
    }
}

fn paths(text: &str) -> Option<Vec<String>> {
    let list = squeal_json::parse(text).ok()?;
    let names = list.as_array()?.iter();
    names.map(|p| p.as_str().map(str::to_owned)).collect()
}
