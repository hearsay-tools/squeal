//! Only JSON decoding survives a job, never a run's eligibility or evidence.
//! Bound the retained input, not what the bridge accepts. Larger rows still
//! decode once per job. Four selections cover interleaved tiers.
use super::*;
use std::{collections::VecDeque, sync::Arc};

const REMOTE_BYTES: usize = 2 * 1024 * 1024;
const SELECTION_BYTES: usize = 256 * 1024;
const SELECTIONS: usize = 4;

pub(super) type Files = Arc<HashSet<TestFileRef>>;

#[derive(Default)]
pub(super) struct Decoded {
    remotes: Option<(String, Arc<Value>)>,
    files: VecDeque<(String, Files)>,
}

impl Decoded {
    pub(super) fn remotes(&mut self, tx: &Transaction<'_>) -> Result<Arc<Value>> {
        let Some(raw) = remote::raw(tx, "failed-run-remotes")? else {
            self.remotes = None;
            return Ok(Arc::new(Value::Null));
        };
        if let Some((prior, value)) = &self.remotes
            && *prior == raw
        {
            return Ok(value.clone());
        }
        self.remotes = None;
        let value = Arc::new(parse(&raw).unwrap_or(Value::Null));
        if raw.len() <= REMOTE_BYTES {
            self.remotes = Some((raw, value.clone()));
        }
        Ok(value)
    }

    pub(super) fn selection(&mut self, row: &Row<'_>) -> Result<Option<Selection>> {
        let raw = row.get_ref("test_files")?.as_str()?;
        let selection = |files| -> Result<_> {
            Ok(Selection {
                producer: row.get("worktree_id")?,
                revision: row.get("revision")?,
                start: row.get("started_at")?,
                end: row.get("ended_at")?,
                files,
            })
        };
        if let Some((_, files)) = self.files.iter().find(|(prior, _)| prior == raw) {
            return selection(files.clone()).map(Some);
        }
        let Ok(Value::Array(items)) = parse(raw) else {
            return Ok(None);
        };
        let Some(files) = items
            .iter()
            .map(TestFileRef::from_json)
            .collect::<Option<HashSet<_>>>()
        else {
            return Ok(None);
        };
        let selected = selection(Arc::new(files))?;
        if selected.files.len() != items.len() {
            return Ok(None);
        }
        if raw.len() <= SELECTION_BYTES {
            if self.files.len() == SELECTIONS {
                self.files.pop_front();
            }
            self.files
                .push_back((raw.to_owned(), selected.files.clone()));
        }
        Ok(Some(selected))
    }
}
