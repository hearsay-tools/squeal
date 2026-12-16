//! The ledger is authoritative for bytes. Git supplies only scope (exact
//! ignored dependencies can be present in the ledger) and commit provenance.
use super::*;
use crate::stop_facts::tree::bounded_git;
use std::time::Instant;

#[derive(PartialEq, Eq)]
pub(super) struct File {
    pub blob: String,
    pub size: i64,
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
impl Sources {
    pub fn update(&mut self, db: &Backend, input: &Input) -> io::Result<()> {
        if Arc::ptr_eq(&self.files, &input.files) {
            return Ok(());
        }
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
        let ignored: HashSet<_> = input
            .files
            .keys()
            .filter(|p| !visible.contains(p.as_bytes()))
            .cloned()
            .collect();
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
        if self.started
            && self.head != input.head
            && let Some(head) = &input.head
        {
            let tree = git(db, input, &["ls-tree", "-r", "-z", head])?;
            let blobs: HashMap<_, _> = tree
                .split(|b| *b == 0)
                .filter_map(|row| {
                    let (meta, name) = row.split_at(row.iter().position(|b| *b == b'\t')?);
                    Some((&name[1..], meta.rsplit(|b| *b == b' ').next()?))
                })
                .collect();
            self.committed = changed
                .iter()
                .chain(input.files.keys())
                .filter(|p| {
                    blobs.get(p.as_bytes()).copied()
                        == input.files.get(*p).map(|f| f.blob.as_bytes())
                })
                .cloned()
                .collect();
        } else {
            self.committed.retain(|p| !changed.contains(p));
        }
        self.changes
            .extend(changed.into_iter().map(|p| (p, input.revision)));
        self.started = true;
        self.head.clone_from(&input.head);
        self.ignored = ignored;
        self.files = input.files.clone();
        Ok(())
    }
    pub fn ack(&mut self) {
        self.changes.clear();
        self.committed.clear();
    }
}
