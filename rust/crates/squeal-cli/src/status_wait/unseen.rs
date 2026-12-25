//! Named paths edited since Squeal last recorded them, while no daemon runs
//! (`src/cli/status-unseen.ts`, row 011-444). Nobody has seen such an edit,
//! so the stored results that it can change are not current.
use super::*;
use selection::File;
use squeal_status::notice::edited_on_disk;
use squeal_store::{StoreError, StoreKind};
use squeal_text::words::plural;

/// How many readers a line names before "and N more".
const READERS_SHOWN: usize = 10;

pub(super) struct Edit {
    path: String,
    /// The selected files whose results it leaves not current, by index.
    files: Vec<usize>,
    /// No recorded test file reads the path, so each selected file may.
    uncertain: bool,
}

impl Store {
    /// The edits that only the disk can tell. A running daemon tells its own.
    pub fn unseen(&self, selected: &Selection) -> Result<Vec<Edit>, StoreError> {
        squeal_store::read(&self.paths.store, StoreKind::Main, |db| {
            let mut edits: Vec<Edit> = vec![];
            for ((path, dir), hits) in self.names.iter().zip(&selected.hits) {
                if *dir
                    || edits.iter().any(|e| e.path == *path)
                    || !edited_on_disk(db, &self.id, &self.root, path)?
                {
                    continue;
                }
                let uncertain = hits.is_empty();
                edits.push(Edit {
                    path: path.clone(),
                    files: if uncertain {
                        (0..selected.files.len()).collect()
                    } else {
                        hits.clone()
                    },
                    uncertain,
                });
            }
            Ok(edits)
        })
    }
}

fn why(rev: i64) -> String {
    format!("edited since revision {rev}, not tested yet (no daemon is running)")
}

/// The entry of the file at `at`, in place of its stored class and verdict.
pub(super) fn entry(edits: &[Edit], at: usize, f: &File, rev: i64) -> Option<Value> {
    let path = f.row.test_file.path.as_str();
    let mine: Vec<_> = edits.iter().filter(|e| e.files.contains(&at)).collect();
    let first = mine.iter().find(|e| e.path == path).or(mine.first())?;
    let reason = match (first.path == path, first.uncertain) {
        (true, _) => why(rev),
        (false, true) => format!("may read {}, {}", first.path, why(rev)),
        (false, false) => format!("reads {}, {}", first.path, why(rev)),
    };
    let edited: Vec<_> = mine.iter().map(|e| e.path.clone()).collect();
    let mut entry = f.row.test_file.json();
    insert(&mut entry, "state", "unseen-edit");
    insert(&mut entry, "reason", reason);
    insert(&mut entry, "since", rev);
    insert(&mut entry, "edited", edited);
    Some(entry)
}

pub(super) fn payload(edits: &[Edit], files: &[File], rev: i64) -> Vec<Value> {
    let one = |e: &Edit| {
        let readers: Vec<_> = e.files.iter().map(|&i| reader(files, i)).collect();
        let mut edit = object! {"path"=>e.path.clone(),"since"=>rev,"why"=>"no daemon","reason"=>why(rev),"readers"=>readers};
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
pub(super) fn lines(edits: &[Edit], files: &[File], rev: i64, lines: &mut Vec<String>) {
    if edits.is_empty() {
        return;
    }
    lines.push(format!("Edited, not tested yet ({}):", edits.len()));
    for e in edits {
        lines.push(format!(
            "  {}: {}; run the same command again",
            e.path,
            why(rev)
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
