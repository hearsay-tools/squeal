//! Named paths edited since Squeal last recorded them, even with a live daemon
//! (`src/cli/status-unseen.ts`, row 011-444). Nobody has seen such an edit,
//! so the stored results that it can change are not current.
use super::*;
use selection::File;
use squeal_status::notice::edited_on_disk;
use squeal_store::{Snapshot, StoreError};
use squeal_text::words::plural;

/// How many readers a line names before "and N more".
const READERS_SHOWN: usize = 10;

pub(super) struct Edit {
    path: String,
    since: i64,
    /// The selected files whose results it leaves not current, by index.
    files: Vec<usize>,
    /// No recorded test file reads the path, so each selected file may.
    uncertain: bool,
}

#[cfg(test)]
impl Edit {
    pub fn of(path: &str) -> Self {
        Self {
            path: path.into(),
            since: 1,
            files: vec![],
            uncertain: false,
        }
    }
}

impl Store {
    /// The edits that only the disk can tell.
    pub fn unseen(&self, db: &Snapshot<'_>, sel: &Selection) -> Result<Vec<Edit>, StoreError> {
        let mut edits: Vec<Edit> = vec![];
        for ((path, dir), hits) in self.names.iter().zip(&sel.hits) {
            if *dir
                || edits.iter().any(|e| e.path == *path)
                || !edited_on_disk(db, &self.id, &self.root, path)?
            {
                continue;
            }
            let uncertain = hits.is_empty();
            // The worktree snapshot may already show a newer revision when it
            // is read. Date the edit from the transaction with the old hash.
            let since = match edits.first() {
                Some(edit) => edit.since,
                None => squeal_store::repos::latest_revision(db, &self.id)?.map_or(0, |r| r.number),
            };
            edits.push(Edit {
                since,
                path: path.clone(),
                files: if uncertain {
                    (0..sel.files.len()).collect()
                } else {
                    hits.clone()
                },
                uncertain,
            });
        }
        Ok(edits)
    }
}

pub(super) struct Since {
    rev: i64,
    why: &'static str,
    reason: String,
}

impl Since {
    pub fn of(edits: &[Edit], stopped: bool) -> Option<Self> {
        let rev = edits.first()?.since;
        let (why, detail) = if stopped {
            ("no daemon", "no daemon is running")
        } else if rev == 0 {
            ("starting", "Squeal is still starting")
        } else {
            ("not synced", "Squeal has not recorded the edit yet")
        };
        Some(Self {
            rev,
            why,
            reason: format!("edited since revision {rev}, not tested yet ({detail})"),
        })
    }
}

/// The entry of the file at `at`, in place of its stored class and verdict.
pub(super) fn entry(edits: &[Edit], at: usize, f: &File, since: &Since) -> Option<Value> {
    let path = f.row.test_file.path.as_str();
    let mine: Vec<_> = edits.iter().filter(|e| e.files.contains(&at)).collect();
    let first = mine.iter().find(|e| e.path == path).or(mine.first())?;
    let reason = match (first.path == path, first.uncertain) {
        (true, _) => since.reason.clone(),
        (false, true) => format!("may read {}, {}", first.path, since.reason),
        (false, false) => format!("reads {}, {}", first.path, since.reason),
    };
    let edited: Vec<_> = mine.iter().map(|e| e.path.clone()).collect();
    let mut entry = f.row.test_file.json();
    insert(&mut entry, "state", "unseen-edit");
    insert(&mut entry, "reason", reason);
    insert(&mut entry, "since", since.rev);
    insert(&mut entry, "edited", edited);
    Some(entry)
}

pub(super) fn payload(edits: &[Edit], files: &[File], since: &Since) -> Vec<Value> {
    let one = |e: &Edit| {
        let readers: Vec<_> = e.files.iter().map(|&i| reader(files, i)).collect();
        let mut edit = object! {"path"=>e.path.clone(),"since"=>since.rev,"why"=>since.why,"reason"=>&since.reason,"readers"=>readers};
        if e.uncertain {
            insert(&mut edit, "uncertain", true);
        }
        edit
    };
    edits.iter().map(one).collect()
}

fn reader(files: &[File], at: usize) -> String {
    files[at].row.test_file.path.clone()
}

/// The block before the classes: each edit, then the files that read it.
pub(super) fn lines(edits: &[Edit], files: &[File], since: &Since, lines: &mut Vec<String>) {
    lines.push(format!("Edited, not tested yet ({}):", edits.len()));
    for e in edits {
        lines.push(format!(
            "  {}: {}; run the same command again",
            e.path, since.reason
        ));
        let mut readers: Vec<_> = e.files.iter().map(|&i| reader(files, i)).collect();
        readers.retain(|p| *p != e.path);
        let n = readers.len();
        if n == 0 {
            continue;
        }
        let (result, is) = if n == 1 {
            ("result", "is")
        } else {
            ("results", "are")
        };
        let what = match (e.uncertain, n) {
            (true, 1) => "no recorded test file reads it, so the selected test file may: its result from before the edit is not current".into(),
            (true, _) => format!("no recorded test file reads it, so the {n} selected test files may: their results from before the edit are not current"),
            (false, _) => format!(
                "read by {}, whose {result} from before the edit {is} not current",
                plural(n as f64, "test file")
            ),
        };
        let more = if n > READERS_SHOWN {
            format!(" and {} more", n - READERS_SHOWN)
        } else {
            String::new()
        };
        readers.truncate(READERS_SHOWN);
        lines.push(format!("    {what}: {}{more}", readers.join(", ")));
    }
}
