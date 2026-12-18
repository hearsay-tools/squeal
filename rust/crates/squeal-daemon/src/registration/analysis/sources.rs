//! The ledger is authoritative for bytes. Git supplies only scope (exact
//! ignored dependencies can be present in the ledger) and commit provenance.
use super::*;
use crate::stop_facts::tree::bounded_git;
use std::time::Instant;

#[derive(PartialEq, Eq)]
pub(super) struct File {
    pub blob: String,
    pub size: i64,
    // Coalescing an edit and revert must not lose the intervening movement.
    pub moved_at: Option<u64>,
}
#[derive(Default)]
pub(super) struct Sources {
    files: Arc<HashMap<String, File>>,
    pub ignored: HashSet<String>,
    pub changes: HashMap<String, i64>,
    pub committed: HashSet<String>,
    head: Option<String>,
    started: bool,
}
fn git(db: &Backend, input: &Input, argv: &[&str]) -> io::Result<Vec<u8>> {
    match bounded_git(
        &db.scratch,
        &input.env,
        Instant::now() + Duration::from_secs(5),
        argv,
        16 << 20,
    ) {
        Some((0, bytes)) => Ok(bytes),
        _ => Err(io::Error::other("analysis Git scope unavailable")),
    }
}
// Code and lint must see the same scope even when their jobs are scheduled
// at different times. The first enabled consumer does the bounded probe.
#[derive(Default)]
pub(super) struct Scope(std::sync::OnceLock<io::Result<HashSet<String>>>);
impl Scope {
    fn ignored(db: &Backend, input: &Input) -> io::Result<HashSet<String>> {
        let listing = git(
            db,
            input,
            &[
                "ls-files",
                "--cached",
                "--others",
                "--exclude-standard",
                "-z",
            ],
        )?;
        let visible: HashSet<_> = listing.split(|b| *b == 0).collect();
        let ignored = input
            .files
            .keys()
            .filter(|p| !visible.contains(p.as_bytes()))
            .cloned()
            .collect();
        Ok(ignored)
    }
}

// A commit releases only paths that moved in that commit and whose on-disk
// bytes still match. A previous HEAD's unchanged blobs are not a release.
fn committed(
    db: &Backend,
    input: &Input,
    previous: Option<&str>,
    head: &str,
) -> io::Result<HashSet<String>> {
    let mut result = HashSet::new();
    let mut consider = |path: &[u8], blob: &[u8]| {
        if let Ok(path) = str::from_utf8(path) {
            let matches = match input.files.get(path) {
                Some(file) => file.blob.as_bytes() == blob,
                None => blob.iter().all(|b| *b == b'0'),
            };
            if matches {
                result.insert(path.to_owned());
            }
        }
    };
    if let Some(old) = previous {
        let diff = git(
            db,
            input,
            &[
                "diff-tree",
                "--raw",
                "--no-abbrev",
                "-r",
                "-z",
                "--no-renames",
                old,
                head,
                "--",
            ],
        )?;
        let mut fields = diff.split(|b| *b == 0);
        while let Some(meta) = fields.next().filter(|m| !m.is_empty()) {
            let blob = meta
                .split(|b| *b == b' ')
                .nth(3)
                .ok_or(io::ErrorKind::InvalidData)?;
            consider(fields.next().ok_or(io::ErrorKind::InvalidData)?, blob);
        }
    } else {
        let tree = git(db, input, &["ls-tree", "-r", "-z", head])?;
        for row in tree.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            let (meta, path) = row.split_at(
                row.iter()
                    .position(|b| *b == b'\t')
                    .ok_or(io::ErrorKind::InvalidData)?,
            );
            consider(&path[1..], meta.rsplit(|b| *b == b' ').next().unwrap());
        }
    }
    Ok(result)
}
impl Sources {
    pub fn update(&mut self, db: &Backend, input: &Input) -> io::Result<()> {
        if Arc::ptr_eq(&self.files, &input.files) {
            return Ok(());
        }
        let ignored = input
            .scope
            .0
            .get_or_init(|| Scope::ignored(db, input))
            .as_ref()
            .map_err(|e| io::Error::other(e.to_string()))?;
        let mut changed = HashSet::new();
        for path in self.files.keys().chain(input.files.keys()) {
            if self.files.get(path) != input.files.get(path)
                || self.ignored.contains(path) != ignored.contains(path)
            {
                changed.insert(path.clone());
            }
        }
        if !self.started {
            // A shutdown may have committed the ledger but not this pass.
            // Include durable paths missing from the new seed (deletions).
            let sql = if db.kind == StoreKind::Code {
                "SELECT path FROM files WHERE worktree_id=?"
            } else {
                "SELECT DISTINCT path FROM states s JOIN checks c ON s.check_id=c.id WHERE worktree_id=?"
            };
            changed.extend(db.read(|tx| {
                tx.prepare(sql)?
                    .query_map([&db.id], |r| r.get(0))?
                    .collect::<rusqlite::Result<Vec<String>>>()
            })?);
        }
        if db.kind == StoreKind::Code
            && self.started
            && self.head != input.head
            && let Some(head) = &input.head
        {
            let moved = committed(db, input, self.head.as_deref(), head)?;
            self.committed.retain(|p| !changed.contains(p));
            self.committed.extend(moved);
        } else {
            self.committed.retain(|p| !changed.contains(p));
        }
        self.changes
            .extend(changed.into_iter().map(|p| (p, input.revision)));
        self.started = true;
        self.head.clone_from(&input.head);
        self.ignored.clone_from(ignored);
        self.files = input.files.clone();
        Ok(())
    }
    pub fn ack(&mut self) {
        self.changes.clear();
        self.committed.clear();
    }
}
